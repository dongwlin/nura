//! Service registry and service scaffolding for the reminder application.

pub mod autostart;
pub mod idle;
pub mod notification;
pub mod reminder_service;
pub mod scheduler;
pub mod sound;
pub mod tray;

use std::sync::Arc;

use autostart::AutostartService;
use idle::IdleService;
use notification::NotificationService;
use reminder_service::ReminderService;
use scheduler::SchedulerService;
use sound::SoundService;
use tray::TrayService;

use crate::utils::SharedClock;

#[derive(Clone)]
pub struct ServiceRegistry {
    clock: SharedClock,
    reminder: Arc<ReminderService>,
    scheduler: Arc<SchedulerService>,
    notification: Arc<NotificationService>,
    sound: Arc<SoundService>,
    tray: Arc<TrayService>,
    idle: Arc<IdleService>,
    autostart: Arc<AutostartService>,
}

impl ServiceRegistry {
    pub fn new(clock: SharedClock) -> Self {
        Self {
            reminder: Arc::new(ReminderService::new()),
            scheduler: Arc::new(SchedulerService::new(clock.clone())),
            notification: Arc::new(NotificationService::new()),
            sound: Arc::new(SoundService::new()),
            tray: Arc::new(TrayService::new()),
            idle: Arc::new(IdleService::new()),
            autostart: Arc::new(AutostartService::new()),
            clock,
        }
    }

    pub fn clock(&self) -> SharedClock {
        self.clock.clone()
    }

    pub fn reminder(&self) -> Arc<ReminderService> {
        Arc::clone(&self.reminder)
    }

    pub fn scheduler(&self) -> Arc<SchedulerService> {
        Arc::clone(&self.scheduler)
    }

    pub fn notification(&self) -> Arc<NotificationService> {
        Arc::clone(&self.notification)
    }

    pub fn sound(&self) -> Arc<SoundService> {
        Arc::clone(&self.sound)
    }

    pub fn tray(&self) -> Arc<TrayService> {
        Arc::clone(&self.tray)
    }

    pub fn idle(&self) -> Arc<IdleService> {
        Arc::clone(&self.idle)
    }

    pub fn autostart(&self) -> Arc<AutostartService> {
        Arc::clone(&self.autostart)
    }
}
