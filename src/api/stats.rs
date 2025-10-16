use axum::{
    http::StatusCode,
    response::Json,
};

use crate::models::ServiceStats;

pub async fn get_stats() -> Result<Json<ServiceStats>, StatusCode> {
    // TODO: Implement actual stats collection
    let stats = ServiceStats {
        total_issues_processed: 0,
        duplicates_found: 0,
        average_processing_time_ms: 0,
        last_processed_at: None,
    };
    
    Ok(Json(stats))
}
