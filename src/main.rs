use std::{io::IsTerminal, net::SocketAddr};

use tommy_sangria::{app, auth, backup, config::Config, db, state::AppState};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let config = Config::from_env()?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => serve(config).await,
        ["admin", verb, user] => {
            let pool = db::open(&config.database_path).await?;
            println!("{}", auth::cli(&pool, verb, user, &read_password()?).await?);
            Ok(())
        }
        ["respaldo", dir, rest @ ..] => {
            let keep = match rest {
                [] => 14,
                [n] => n.parse().map_err(|_| "La cantidad de copias debe ser un número.")?,
                _ => return Err(USAGE.into()),
            };
            let copy = backup::run(&config.database_path, dir.as_ref(), keep).await?;
            println!("Copia lista y revisada: {}", copy.display());
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

const USAGE: &str = "Órdenes: «admin crear <usuario>», «admin clave <usuario>», «respaldo <carpeta> [cuántas conservar]». Sin orden, inicia la página.";

async fn serve(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    let bind = config.bind;
    let pool = db::open(&config.database_path).await?;
    tracing::info!("escuchando en {bind} ({})", config.base_url);
    if !config.indexable {
        tracing::info!("INDEXABLE=false: los buscadores no mostrarán esta página");
    }
    let listener = tokio::net::TcpListener::bind(bind).await?;
    axum::serve(
        listener,
        app(AppState::new(config, pool.clone())).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(stop_signal())
    .await?;
    // Al cerrar, SQLite junta el registro WAL con la base.
    pool.close().await;
    tracing::info!("detenido");
    Ok(())
}

/// Ctrl+C en la consola o la señal con que systemd detiene el servicio.
async fn stop_signal() {
    let interrupt = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! { () = interrupt => {}, () = terminate => {} }
}

/// La clave nunca va como argumento: quedaría en el historial de la consola.
fn read_password() -> Result<String, Box<dyn std::error::Error>> {
    if std::io::stdin().is_terminal() {
        let first = rpassword::prompt_password("Contraseña (mínimo 12 caracteres, no se muestra): ")?;
        if first != rpassword::prompt_password("Repítela: ")? {
            return Err("Las contraseñas no coinciden.".into());
        }
        return Ok(first);
    }
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}
