//! Configuración por variables de entorno. Nada de esto llega al navegador salvo `base_url`.

use ipnet::IpNet;
use std::{env, net::SocketAddr, path::PathBuf};

use axum::http::HeaderName;

#[derive(Clone, Debug)]
pub struct Config {
    pub bind: SocketAddr,
    pub base_url: String,
    pub database_path: PathBuf,
    /// Cabecera con la IP real que pone el proxy de confianza (p. ej. `x-forwarded-for`).
    /// Sin definir se usa la IP de la conexión: nunca se confía en `X-Forwarded-For` por defecto.
    pub client_ip_header: Option<HeaderName>,
    /// Solo se cree en esa cabecera si la conexión viene de una de estas direcciones.
    pub trusted_proxies: Vec<IpNet>,
    pub indexable: bool,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let var = |k: &str, d: &str| env::var(k).unwrap_or_else(|_| d.to_owned());
        let base_url = var("BASE_URL", "http://localhost:8080").trim_end_matches('/').to_owned();
        if !base_url.starts_with("https://") && !base_url.starts_with("http://localhost") {
            return Err("BASE_URL debe usar https:// (http solo se admite en localhost)".into());
        }
        let client_ip_header = match env::var("CLIENT_IP_HEADER") {
            Ok(h) => Some(h.parse().map_err(|e| format!("CLIENT_IP_HEADER: {e}"))?),
            // Este programa no hace HTTPS: con https:// siempre hay un proxy delante. Sin la cabecera,
            // todos los clientes compartirían la IP del proxy y se bloquearían entre sí.
            Err(_) if base_url.starts_with("https://") => {
                return Err("Falta CLIENT_IP_HEADER (con Caddy: x-forwarded-for)".into());
            }
            Err(_) => None,
        };
        Ok(Self {
            bind: var("BIND", "127.0.0.1:8080").parse().map_err(|e| format!("BIND: {e}"))?,
            base_url,
            database_path: var("DATABASE_PATH", "data/tommy.db").into(),
            client_ip_header,
            trusted_proxies: var("TRUSTED_PROXIES", "127.0.0.1/32,::1/128")
                .split(',')
                .map(|n| n.trim().parse().map_err(|e| format!("TRUSTED_PROXIES «{}»: {e}", n.trim())))
                .collect::<Result<_, _>>()?,
            indexable: var("INDEXABLE", "false") == "true",
        })
    }

    pub fn https(&self) -> bool {
        self.base_url.starts_with("https://")
    }
}
