use std::sync::Mutex;
use std::time::Duration;

#[cfg(target_os = "windows")]
use std::mem::size_of;
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::SystemInformation::GetTickCount;
#[cfg(target_os = "windows")]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IdleObservation {
    pub is_idle: bool,
    pub became_active: bool,
}

#[derive(Debug, Default)]
pub struct IdleService {
    last_is_idle: Mutex<Option<bool>>,
}

impl IdleService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn observe(&self, threshold_minutes: i64) -> IdleObservation {
        self.observe_probe_result(probe_idle_state(idle_threshold(threshold_minutes)))
    }

    fn observe_probe_result(&self, probe_result: Result<bool, IdleProbeError>) -> IdleObservation {
        let mut last_is_idle = match self.last_is_idle.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        let Ok(is_idle) = probe_result else {
            *last_is_idle = Some(false);
            return IdleObservation::default();
        };

        let became_active = matches!(*last_is_idle, Some(true)) && !is_idle;
        *last_is_idle = Some(is_idle);

        IdleObservation {
            is_idle,
            became_active,
        }
    }
}

fn idle_threshold(threshold_minutes: i64) -> Duration {
    let threshold_minutes = u64::try_from(threshold_minutes).unwrap_or_default();

    Duration::from_secs(threshold_minutes.saturating_mul(60))
}

#[derive(Debug, Clone, Copy)]
enum IdleProbeError {
    Unavailable,
}

#[cfg(target_os = "windows")]
fn probe_idle_state(threshold: Duration) -> Result<bool, IdleProbeError> {
    let cb_size =
        u32::try_from(size_of::<LASTINPUTINFO>()).map_err(|_| IdleProbeError::Unavailable)?;
    let mut last_input_info = LASTINPUTINFO {
        cbSize: cb_size,
        dwTime: 0,
    };

    // SAFETY: `last_input_info` points to initialized writable memory and `cbSize`
    // matches the struct size expected by `GetLastInputInfo`.
    if unsafe { GetLastInputInfo(&mut last_input_info) } == 0 {
        return Err(IdleProbeError::Unavailable);
    }

    let threshold_millis = u32::try_from(threshold.as_millis()).unwrap_or(u32::MAX);

    // SAFETY: `GetTickCount` reads OS-managed uptime state and does not require
    // additional caller-side invariants.
    let idle_millis = unsafe { GetTickCount() }.wrapping_sub(last_input_info.dwTime);

    Ok(idle_millis >= threshold_millis)
}

#[cfg(not(target_os = "windows"))]
fn probe_idle_state(_threshold: Duration) -> Result<bool, IdleProbeError> {
    Err(IdleProbeError::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::{IdleObservation, IdleProbeError, IdleService};

    #[test]
    fn observe_probe_result_should_report_idle_without_active_transition() {
        let service = IdleService::new();

        let observation = service.observe_probe_result(Ok(true));

        assert_eq!(
            observation,
            IdleObservation {
                is_idle: true,
                became_active: false,
            }
        );
    }

    #[test]
    fn observe_probe_result_should_detect_idle_to_active_transition() {
        let service = IdleService::new();
        service.observe_probe_result(Ok(true));

        let observation = service.observe_probe_result(Ok(false));

        assert_eq!(
            observation,
            IdleObservation {
                is_idle: false,
                became_active: true,
            }
        );
    }

    #[test]
    fn observe_probe_result_should_fall_back_to_active_without_recovery_signal() {
        let service = IdleService::new();
        service.observe_probe_result(Ok(true));

        let observation = service.observe_probe_result(Err(IdleProbeError::Unavailable));
        let next_observation = service.observe_probe_result(Ok(false));

        assert_eq!(observation, IdleObservation::default());
        assert_eq!(next_observation, IdleObservation::default());
    }
}
