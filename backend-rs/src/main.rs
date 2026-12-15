//! Startpunkt: liest die Konfiguration aus der Umgebung und startet den Server.

use std::env;

use tokio::{net::TcpListener, signal};
use tracing_subscriber::EnvFilter;

/// Port, falls `PORT` nicht gesetzt ist (wie beim Spring-Backend).
const DEFAULT_PORT: u16 = 8080;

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

    let port = match env::var("PORT") {
        Ok(value) => value
            .parse::<u16>()
            .map_err(|e| format!("PORT '{value}' ist ungültig: {e}"))?,
        Err(_) => DEFAULT_PORT,
    };

    // Ohne `DATABASE_URL` gibt es nichts zu tun: sofort mit klarer Meldung abbrechen.
    let database_url = env::var("DATABASE_URL").map_err(|_| "DATABASE_URL ist nicht gesetzt")?;
    let pool = recur_backend::db::connect(&database_url).await?;
    recur_backend::db::migrate(&pool).await?;

    let listener = TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!("Server läuft auf Port {port}");

    axum::serve(listener, recur_backend::app(pool))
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
