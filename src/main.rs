use anyhow::Result;
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::{info, error};

use issue_duplicate_detector::{
    api::create_router,
    config::Config,
    github::GitHubClient,
    processing::{Embedder, IssueIngestionService, Worker},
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

    // Initialize GitHub client
    let github_client = GitHubClient::new(
        config.github.token.clone(),
        config.github.repo.clone(),
    )?;
    info!("GitHub client initialized");

    // Check issue counts and perform ingestion if needed
    let ingestion_service = IssueIngestionService::new(
        config.clone(),
        github_client.clone(),
        embedder.clone(),
        vector_store.clone(),
    );

    let stored_count = vector_store.count().await?;
    let github_count = github_client.get_issue_count(config.filtering.include_closed).await?;
    
    info!("Issue count comparison: stored={}, github={}", stored_count, github_count);

    if stored_count == 0 {
        info!("Vector database is empty, starting initial issue ingestion");
        match ingestion_service.ingest_all_issues().await {
            Ok(count) => info!("Initial ingestion completed: {} issues processed", count),
            Err(e) => {
                error!("Initial ingestion failed: {}", e);
                return Err(e);
            }
        }
    } else if stored_count < github_count {
        let missing_count = github_count - stored_count;
        info!("Found {} missing issues, starting incremental ingestion", missing_count);
        match ingestion_service.ingest_missing_issues().await {
            Ok(count) => info!("Incremental ingestion completed: {} issues processed", count),
            Err(e) => {
                error!("Incremental ingestion failed: {}", e);
                return Err(e);
            }
        }
    } else {
        info!("Vector database is up to date with {} issues", stored_count);
    }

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
