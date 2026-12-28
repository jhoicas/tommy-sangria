//! Configuración por variables de entorno. Nada de esto llega al navegador salvo `base_url`.

use std::{env, net::SocketAddr, path::PathBuf};

use axum::http::HeaderName;

#[derive(Clone, Debug)]
pub struct Config {
    pub bind: SocketAddr,
    pub base_url: String,
    pub database_path: PathBuf,
    /// Cabecera con la IP real que pone el proxy de confianza (p. ej. `fly-client-ip`).
    /// Sin definir se usa la IP de la conexión: nunca se confía en `X-Forwarded-For` por defecto.
    pub client_ip_header: Option<HeaderName>,
    pub indexable: bool,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let var = |k: &str, d: &str| env::var(k).unwrap_or_else(|_| d.to_owned());
        let base_url = var("BASE_URL", "http://localhost:8080").trim_end_matches('/').to_owned();
        if !base_url.starts_with("https://") && !base_url.starts_with("http://localhost") {
            return Err("BASE_URL debe usar https:// (http solo se admite en localhost)".into());
        }
        Ok(Self {
            bind: var("BIND", "127.0.0.1:8080").parse().map_err(|e| format!("BIND: {e}"))?,
            base_url,
            database_path: var("DATABASE_PATH", "data/tommy.db").into(),
            client_ip_header: match env::var("CLIENT_IP_HEADER") {
                Ok(h) => Some(h.parse().map_err(|e| format!("CLIENT_IP_HEADER: {e}"))?),
                Err(_) => None,
            },
            indexable: var("INDEXABLE", "false") == "true",
        })
    }

    pub fn https(&self) -> bool {
        self.base_url.starts_with("https://")
    }
}
