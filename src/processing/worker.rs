use anyhow::Result;
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::{error, info, warn};

use crate::{
    config::Config,
    github::GitHubClient,
    models::IssueData,
    processing::{Embedder, LLMVerifier, SimilarityCalculator},
    storage::VectorStore,
};

pub struct Worker {
    config: Config,
    embedder: Arc<Embedder>,
    similarity_calc: SimilarityCalculator,
    llm_verifier: LLMVerifier,
    github_client: GitHubClient,
    vector_store: Arc<VectorStore>,
}

impl Worker {
    pub fn new(
        config: Config,
        embedder: Arc<Embedder>,
        vector_store: Arc<VectorStore>,
    ) -> Result<Self> {
        let similarity_calc = SimilarityCalculator::new(config.clone());
        let llm_verifier = LLMVerifier::new(config.clone())?;
        let github_client = GitHubClient::new(
            config.github.token.clone(),
            config.github.repo.clone(),
        )?;

        Ok(Self {
            config,
            embedder,
            similarity_calc,
            llm_verifier,
            github_client,
            vector_store,
        })
    }

    pub async fn run(
        self,
        mut receiver: mpsc::UnboundedReceiver<IssueData>,
    ) {
        info!("Background worker started");

        while let Some(issue) = receiver.recv().await {
            if let Err(e) = self.process_issue(issue).await {
                error!("Failed to process issue: {}", e);
            }
        }

        info!("Background worker stopped");
    }

    async fn process_issue(&self, issue: IssueData) -> Result<()> {
        let start_time = std::time::Instant::now();
        info!("Processing issue #{}: {}", issue.issue_number, issue.title);

        // Check if we should skip this issue
        if self.should_skip_issue(&issue) {
            info!("Skipping issue #{} due to filtering rules", issue.issue_number);
            return Ok(());
        }

        // Generate embedding
        let text = format!("{} {} {}", 
            issue.title, 
            issue.body, 
            issue.labels.join(" ")
        );
        let embedding = self.embedder.embed(&text)?;

        // Search for similar issues
        let candidates = self.vector_store.search_similar(&embedding, 5).await?;

        if candidates.is_empty() {
            info!("No similar issues found for #{}", issue.issue_number);
            self.store_issue(&issue, &embedding).await?;
            return Ok(());
        }

        // Calculate composite scores
        let mut scored_candidates = Vec::new();
        for candidate in candidates {
            let text_sim = SimilarityCalculator::cosine_similarity(&embedding, &candidate.embedding);
            let composite_score = self.similarity_calc.calculate_composite_score(
                &issue,
                &candidate.issue,
                text_sim,
            );

            if composite_score >= self.config.similarity.threshold {
                scored_candidates.push(crate::models::SimilarityResult {
                    issue_number: candidate.issue.issue_number,
                    score: composite_score,
                    title: candidate.issue.title.clone(),
                    state: candidate.issue.state.clone(),
                    labels: candidate.issue.labels.clone(),
                });
            }
        }

        if scored_candidates.is_empty() {
            info!("No candidates above threshold for issue #{}", issue.issue_number);
            self.store_issue(&issue, &embedding).await?;
            return Ok(());
        }

        // Sort by score (highest first)
        scored_candidates.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());

        // Verify with LLM
        let verifications = self.llm_verifier.verify_duplicate(&issue, &scored_candidates).await?;

        // Check for confirmed duplicates
        let confirmed_duplicates: Vec<_> = verifications
            .iter()
            .filter(|v| v.is_duplicate)
            .collect();

        if !confirmed_duplicates.is_empty() {
            info!("Found {} confirmed duplicates for issue #{}", 
                confirmed_duplicates.len(), issue.issue_number);

            // Post comment for the highest confidence duplicate
            if let Some(best_match) = confirmed_duplicates.first() {
                if let Err(e) = self.github_client.post_comment(issue.issue_number, best_match).await {
                    warn!("Failed to post comment: {}", e);
                }
            }
        }

        // Store the issue and its verifications
        self.store_issue_with_verifications(&issue, &embedding, &verifications).await?;

        let processing_time = start_time.elapsed();
        info!("Processed issue #{} in {:?}", issue.issue_number, processing_time);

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

    async fn store_issue(&self, issue: &IssueData, embedding: &[f32]) -> Result<()> {
        self.vector_store.store_issue(issue, embedding).await
    }

    async fn store_issue_with_verifications(
        &self,
        issue: &IssueData,
        embedding: &[f32],
        verifications: &[crate::models::LLMVerification],
    ) -> Result<()> {
        self.vector_store.store_issue_with_verifications(issue, embedding, verifications).await
    }
}
