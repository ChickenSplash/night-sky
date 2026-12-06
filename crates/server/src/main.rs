//! A shell for future multiplayer: ships and server-authoritative physics
//! will live here. Today it only answers `/health`.

use anyhow::{Context, Result};
use axum::{Json, Router, routing::get};

#[tokio::main]
async fn main() -> Result<()> {
    let bind = std::env::var("SPACE_BIND").unwrap_or_else(|_| "127.0.0.1:4321".into());
    let listener = tokio::net::TcpListener::bind(&bind)
        .await
        .context("Cannot bind port 4321. Is another Night Sky server running?")?;
    println!("Night Sky server: http://{bind}/health (Ctrl+C to stop)");
    axum::serve(listener, app())
        .with_graceful_shutdown(async {
            tokio::signal::ctrl_c().await.ok();
        })
        .await?;
    Ok(())
}

fn app() -> Router {
    Router::new().route("/health", get(health))
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({"service": "night-sky", "status": "ok"}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn health_reports_the_service() {
        let Json(body) = health().await;
        assert_eq!(body["service"], "night-sky");
        assert_eq!(body["status"], "ok");
    }
}
