mod api;
mod entity;
mod error;
mod proto;
mod util;

use std::time::Duration;

use axum::Router;
use sea_orm::{ConnectOptions, Database, DatabaseConnection};
use tower_http::cors::CorsLayer;
use tracing_subscriber::EnvFilter;

/// Default DSN; override with `DATABASE_URL`.
const DEFAULT_DATABASE_URL: &str = "postgres://films:films@localhost:5432/films";
/// Default listen address; override with `ADDR`.
const DEFAULT_ADDR: &str = "127.0.0.1:8080";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,films_backend=debug")),
        )
        .init();

    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.to_string());
    let addr = std::env::var("ADDR").unwrap_or_else(|_| DEFAULT_ADDR.to_string());

    let db = connect_with_retry(&database_url).await?;

    let app = Router::new()
        .merge(api::router())
        .layer(CorsLayer::permissive())
        .with_state(db);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("listening on http://{addr}");

    axum::serve(listener, app).await?;
    Ok(())
}

/// The database may still be coming up (docker compose / `bun run infra`),
/// so retry the connection for a few seconds before giving up.
async fn connect_with_retry(
    database_url: &str,
) -> Result<DatabaseConnection, Box<dyn std::error::Error>> {
    const MAX_ATTEMPTS: u32 = 30;

    let mut options = ConnectOptions::new(database_url.to_owned());
    options
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(2));

    for attempt in 1..=MAX_ATTEMPTS {
        match Database::connect(options.clone()).await {
            Ok(db) => return Ok(db),
            Err(err) if attempt < MAX_ATTEMPTS => {
                tracing::warn!(
                    "database not reachable yet (attempt {attempt}/{MAX_ATTEMPTS}): {err}"
                );
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            Err(err) => return Err(format!("could not connect to database: {err}").into()),
        }
    }

    unreachable!("loop in connect_with_retry either returns or panics")
}
