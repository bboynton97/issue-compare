use anyhow::Result;
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::{info, error};

use issue_duplicate_detector::{
    api::create_router,
    config::Config,
    processing::{Embedder, Worker},
    storage::VectorStore,
};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter("issue_duplicate_detector=info,tower_http=debug")
        .init();

    info!("Starting Issue Duplicate Detector");

    // Load configuration
    let config = Config::load()?;
    info!("Configuration loaded successfully");

    // Create data directory if it doesn't exist
    tokio::fs::create_dir_all(&config.storage.data_dir).await?;

    // Initialize vector store
    let vector_store = Arc::new(VectorStore::new(&config.storage.data_dir).await?);
    info!("Vector store initialized");

    // Initialize embedder
    let embedder = Arc::new(Embedder::new(
        "models/all-MiniLM-L6-v2.onnx",
        "models/tokenizer.json",
    )?);
    info!("Embedder initialized");

    // Create channel for background worker
    let (issue_sender, issue_receiver) = mpsc::unbounded_channel();

    // Start background worker
    let worker = Worker::new(config.clone(), embedder.clone(), vector_store.clone())?;
    let worker_handle = tokio::spawn(async move {
        worker.run(issue_receiver).await;
    });

    // Create Axum router
    let app = create_router(issue_sender);

    // Start HTTP server
    let listener = tokio::net::TcpListener::bind(format!("{}:{}", config.server.host, config.server.port)).await?;
    info!("Server listening on {}:{}", config.server.host, config.server.port);

    // Start server
    let server_handle = tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            error!("Server error: {}", e);
        }
    });

    // Wait for either the server or worker to finish
    tokio::select! {
        _ = server_handle => {
            info!("Server stopped");
        }
        _ = worker_handle => {
            info!("Worker stopped");
        }
    }

    Ok(())
}
