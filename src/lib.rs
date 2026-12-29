// Una petición nunca debe poder tumbar un hilo: fuera de las pruebas, nada de `unwrap` ni índices sin revisar.
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::indexing_slicing,
        clippy::string_slice
    )
)]

pub mod admin;
pub mod art;
pub mod assets;
pub mod auth;
pub mod backup;
pub mod cache;
pub mod chat;
pub mod config;
pub mod db;
pub mod error;
pub mod format;
pub mod order;
pub mod photos;
pub mod routes;
pub mod security;
pub mod seo;
pub mod state;
pub mod views;

pub use routes::app;
