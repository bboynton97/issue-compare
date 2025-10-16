use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::Json,
};
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;

use crate::{
    config::Config,
    models::{GitHubWebhookPayload, IssueData},
};

type HmacSha256 = Hmac<Sha256>;

pub async fn github_webhook(
    State(sender): State<tokio::sync::mpsc::UnboundedSender<IssueData>>,
    headers: HeaderMap,
    body: String,
) -> Result<Json<Value>, StatusCode> {
    // Verify webhook signature
    if let Err(_) = verify_webhook_signature(&headers, &body) {
        tracing::warn!("Invalid webhook signature");
        return Err(StatusCode::UNAUTHORIZED);
    }

    // Parse webhook payload
    let payload: GitHubWebhookPayload = match serde_json::from_str(&body) {
        Ok(p) => p,
        Err(e) => {
            tracing::error!("Failed to parse webhook payload: {}", e);
            return Err(StatusCode::BAD_REQUEST);
        }
    };

    // Only process issue opened/reopened events
    if !matches!(payload.action.as_str(), "opened" | "reopened") {
        tracing::debug!("Ignoring webhook action: {}", payload.action);
        return Ok(Json(json!({"status": "ignored"})));
    }

    // Convert to our internal format
    let issue_data = IssueData {
        issue_number: payload.issue.number,
        title: payload.issue.title,
        body: payload.issue.body.unwrap_or_default(),
        labels: payload.issue.labels.into_iter().map(|l| l.name).collect(),
        state: payload.issue.state,
        author: payload.issue.user.login,
        created_at: chrono::DateTime::parse_from_rfc3339(&payload.issue.created_at)
            .unwrap_or_default()
            .with_timezone(&chrono::Utc),
        repo: payload.repository.full_name,
        url: payload.issue.html_url,
    };

    // Send to background worker
    if let Err(e) = sender.send(issue_data) {
        tracing::error!("Failed to send issue to worker: {}", e);
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }

    tracing::info!("Queued issue #{} for processing", payload.issue.number);
    Ok(Json(json!({"status": "queued"})))
}

fn verify_webhook_signature(headers: &HeaderMap, body: &str) -> Result<(), String> {
    let signature_header = headers
        .get("X-Hub-Signature-256")
        .ok_or("Missing signature header")?
        .to_str()
        .map_err(|_| "Invalid signature header")?;

    let config = Config::load().map_err(|e| format!("Config error: {}", e))?;
    let secret = config.github.webhook_secret.as_bytes();

    let mut mac = HmacSha256::new_from_slice(secret)
        .map_err(|_| "Invalid secret key")?;
    mac.update(body.as_bytes());
    let expected_signature = format!("sha256={}", hex::encode(mac.finalize().into_bytes()));

    if signature_header != expected_signature {
        return Err("Signature mismatch".to_string());
    }

    Ok(())
}
