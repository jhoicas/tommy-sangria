use std::net::SocketAddr;

use tommy_sangria::{app, config::Config, db, state::AppState};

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
