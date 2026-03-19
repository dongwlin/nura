use std::path::{Path, PathBuf};

use tauri::{path::BaseDirectory, AppHandle, Manager, Runtime};

pub const REMINDER_SOUND_RESOURCE_PATH: &str = "sounds/reminder.wav";

#[derive(Debug, Default)]
pub struct SoundService;

impl SoundService {
    pub fn new() -> Self {
        Self
    }

    pub fn play_due_reminder<R: Runtime>(&self, app: &AppHandle<R>) {
        let Some(sound_path) = resolve_reminder_sound_path(app) else {
            return;
        };

        if let Err(error) = play_sound(&sound_path) {
            eprintln!(
                "failed to play reminder sound from {}: {error}",
                sound_path.display()
            );
        }
    }
}

pub fn resolve_reminder_sound_path<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    if let Ok(path) = app
        .path()
        .resolve(REMINDER_SOUND_RESOURCE_PATH, BaseDirectory::Resource)
    {
        if path.is_file() {
            return Some(path);
        }
    }

    let development_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("reminder.wav");
    if development_path.is_file() {
        return Some(development_path);
    }

    eprintln!("failed to resolve reminder sound resource path");
    None
}

#[cfg(target_os = "windows")]
fn play_sound(path: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};

    let wide_path: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let play_result = unsafe {
        PlaySoundW(
            wide_path.as_ptr(),
            std::ptr::null_mut(),
            SND_ASYNC | SND_FILENAME | SND_NODEFAULT,
        )
    };

    if play_result == 0 {
        return Err(std::io::Error::last_os_error());
    }

    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn play_sound(_path: &Path) -> std::io::Result<()> {
    Ok(())
}
