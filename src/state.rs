use std::sync::Arc;

use sqlx::SqlitePool;

use crate::{config::Config, security::Limiters};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub db: SqlitePool,
    pub limits: Arc<Limiters>,
}

impl AppState {
    pub fn new(config: Config, db: SqlitePool) -> Self {
        Self { config: Arc::new(config), db, limits: Arc::new(Limiters::default()) }
    }
}
