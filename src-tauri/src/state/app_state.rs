use crate::db::DatabaseContext;
use crate::services::ServiceRegistry;
use crate::utils::SharedClock;

#[derive(Clone)]
pub struct AppState {
    clock: SharedClock,
    database: DatabaseContext,
    services: ServiceRegistry,
}

impl AppState {
    pub fn new(clock: SharedClock, database: DatabaseContext, services: ServiceRegistry) -> Self {
        Self {
            clock,
            database,
            services,
        }
    }

    pub fn clock(&self) -> SharedClock {
        self.clock.clone()
    }

    pub fn database(&self) -> &DatabaseContext {
        &self.database
    }

    pub fn services(&self) -> &ServiceRegistry {
        &self.services
    }
}
