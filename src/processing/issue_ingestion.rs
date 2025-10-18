use anyhow::Result;
use std::sync::Arc;
use tracing::{info, error};

use crate::{
    config::Config,
    github::GitHubClient,
    models::IssueData,
    processing::Embedder,
    storage::VectorStore,
};

pub struct IssueIngestionService {
    config: Config,
    github_client: GitHubClient,
    embedder: Arc<Embedder>,
    vector_store: Arc<VectorStore>,
}

impl IssueIngestionService {
    pub fn new(
        config: Config,
        github_client: GitHubClient,
        embedder: Arc<Embedder>,
        vector_store: Arc<VectorStore>,
    ) -> Self {
        Self {
            config,
            github_client,
            embedder,
            vector_store,
        }
    }

    pub async fn ingest_all_issues(&self) -> Result<usize> {
        info!("Starting bulk issue ingestion");
        
        // Fetch all issues from GitHub
        let issues = self.github_client
            .fetch_all_issues(self.config.filtering.include_closed)
            .await?;

        if issues.is_empty() {
            info!("No issues found in repository");
            return Ok(0);
        }

        info!("Found {} issues to process", issues.len());

        let mut processed_count = 0;
        let mut skipped_count = 0;

        for issue in issues {
            if self.should_skip_issue(&issue) {
                skipped_count += 1;
                continue;
            }

            match self.process_issue_for_ingestion(&issue).await {
                Ok(_) => {
                    processed_count += 1;
                    if processed_count % 10 == 0 {
                        info!("Processed {} issues so far...", processed_count);
                    }
                }
                Err(e) => {
                    error!("Failed to process issue #{}: {}", issue.issue_number, e);
                }
            }
        }

        info!(
            "Bulk ingestion completed: {} processed, {} skipped",
            processed_count, skipped_count
        );

        Ok(processed_count)
    }

    pub async fn ingest_missing_issues(&self) -> Result<usize> {
        info!("Starting incremental issue ingestion");
        
        // Get the highest issue number we have stored
        let highest_stored = self.vector_store.get_highest_issue_number().await?;
        
        if let Some(highest) = highest_stored {
            info!("Highest stored issue number: #{}", highest);
            
            // Fetch only issues newer than our highest stored issue
            let issues = self.github_client
                .fetch_issues_since(highest, self.config.filtering.include_closed)
                .await?;

            if issues.is_empty() {
                info!("No new issues found since #{}", highest);
                return Ok(0);
            }

            info!("Found {} new issues to process", issues.len());

            let mut processed_count = 0;
            let mut skipped_count = 0;

            for issue in issues {
                if self.should_skip_issue(&issue) {
                    skipped_count += 1;
                    continue;
                }

                match self.process_issue_for_ingestion(&issue).await {
                    Ok(_) => {
                        processed_count += 1;
                        if processed_count % 10 == 0 {
                            info!("Processed {} new issues so far...", processed_count);
                        }
                    }
                    Err(e) => {
                        error!("Failed to process issue #{}: {}", issue.issue_number, e);
                    }
                }
            }

            info!(
                "Incremental ingestion completed: {} processed, {} skipped",
                processed_count, skipped_count
            );

            Ok(processed_count)
        } else {
            // No issues stored, do full ingestion
            info!("No issues stored, performing full ingestion");
            self.ingest_all_issues().await
        }
    }

    async fn process_issue_for_ingestion(&self, issue: &IssueData) -> Result<()> {
        // Generate embedding
        let text = format!("{} {} {}", 
            issue.title, 
            issue.body, 
            issue.labels.join(" ")
        );
        let embedding = self.embedder.embed(&text)?;

        // Store the issue in the vector database
        self.vector_store.store_issue(issue, &embedding).await?;

        Ok(())
    }

    fn should_skip_issue(&self, issue: &IssueData) -> bool {
        // Skip if issue has excluded labels
        for label in &issue.labels {
            if self.config.filtering.exclude_labels.contains(label) {
                return true;
            }
        }

        // Skip if too old (if lookback_days is set)
        if self.config.filtering.lookback_days > 0 {
            let cutoff = chrono::Utc::now() - chrono::Duration::days(self.config.filtering.lookback_days as i64);
            if issue.created_at < cutoff {
                return true;
            }
        }

        false
    }
}
