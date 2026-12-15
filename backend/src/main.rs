//! Startpunkt: liest die Konfiguration aus der Umgebung und startet den Server.

use std::sync::Arc;

use recur_backend::{
    AppState,
    auth::Authenticator,
    config::Config,
    push::{EndpointPolicy, PushService},
};
use tokio::{net::TcpListener, signal};
use tracing_subscriber::EnvFilter;

/// `#[tokio::main]` macht aus `async fn main` eine normale `main`, die die
/// Tokio-Laufzeit startet. Der Rückgabetyp `Result<(), Box<dyn Error>>` erlaubt
/// `?` auf jedem Fehler: Schlägt etwas fehl, beendet sich das Programm mit
/// einer Fehlermeldung.
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // `.env` ist optional (lokal). In Docker kommen die Werte direkt aus der Umgebung.
    dotenvy::dotenv().ok();

    // Log-Level über `RUST_LOG`, z. B. `RUST_LOG=debug`. Standard: `info`.
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    // Fehlt eine Pflichtvariable, bricht der Start mit klarer Meldung ab.
    let config = Config::from_env()?;
    let pool = recur_backend::db::connect(&config.database_url).await?;
    recur_backend::db::migrate(&pool).await?;
    // Ungültige oder nicht zusammenpassende VAPID-Keys sind ein Startfehler.
    let push = config
        .vapid
        .as_ref()
        .map(|vapid| PushService::new(vapid, EndpointPolicy::KnownServices))
        .transpose()?
        .map(Arc::new);
    let state = AppState {
        pool,
        auth: Arc::new(Authenticator::new(config.auth)),
        push,
    };
    recur_backend::reminders::spawn(state.clone());

    let listener = TcpListener::bind(("0.0.0.0", config.port)).await?;
    tracing::info!("Server läuft auf Port {}", config.port);

    axum::serve(listener, recur_backend::app(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

/// Wartet auf Ctrl-C oder SIGTERM (Docker-Stop), damit laufende Anfragen noch fertig werden.
async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("Ctrl-C-Handler konnte nicht installiert werden");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("SIGTERM-Handler konnte nicht installiert werden")
            .recv()
            .await;
    };
    // Auf Nicht-Unix-Systemen gibt es kein SIGTERM: dieser Future wartet ewig.
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
