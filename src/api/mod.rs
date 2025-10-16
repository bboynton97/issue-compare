pub mod health;
pub mod stats;
pub mod webhooks;

use axum::{
    routing::{get, post},
    Router,
};
use tokio::sync::mpsc;

use crate::models::IssueData;

pub fn create_router(
    issue_sender: mpsc::UnboundedSender<IssueData>,
) -> Router {
    Router::new()
        .route("/health", get(health::health_check))
        .route("/webhook/github", post(webhooks::github_webhook))
        .route("/api/stats", get(stats::get_stats))
        .with_state(issue_sender)
}
