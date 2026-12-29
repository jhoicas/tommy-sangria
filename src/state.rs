use std::sync::Arc;

use sqlx::SqlitePool;
use tokio::sync::Semaphore;

use crate::{config::Config, security::Limiters};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub db: SqlitePool,
    pub limits: Arc<Limiters>,
    /// Turnos para trabajo pesado (Argon2 y fotos): evita agotar la memoria de una máquina pequeña.
    pub heavy: Arc<Semaphore>,
}

impl AppState {
    pub fn new(config: Config, db: SqlitePool) -> Self {
        Self { config: Arc::new(config), db, limits: Arc::new(Limiters::default()), heavy: Arc::new(Semaphore::new(2)) }
    }
}
