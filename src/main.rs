use std::{io::IsTerminal, net::SocketAddr};

use tommy_sangria::{app, auth, config::Config, db, state::AppState};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let config = Config::from_env()?;
    let bind = config.bind;
    let pool = db::open(&config.database_path).await?;

    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        let [group, verb, user] = args.as_slice() else {
            return Err("Usa «admin crear <usuario>» o «admin clave <usuario>».".into());
        };
        if group != "admin" {
            return Err(format!("Orden desconocida: {group}").into());
        }
        println!("{}", auth::cli(&pool, verb, user, &read_password()?).await?);
        return Ok(());
    }

    tracing::info!("escuchando en {bind} ({})", config.base_url);

    let listener = tokio::net::TcpListener::bind(bind).await?;
    axum::serve(
        listener,
        app(AppState::new(config, pool)).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;
    Ok(())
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
