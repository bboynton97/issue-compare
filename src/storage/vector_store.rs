use anyhow::Result;
use std::sync::Arc;
use std::collections::HashMap;

use crate::models::{IssueData, LLMVerification, ProcessedIssue};

pub struct VectorStore {
    // Mock implementation using in-memory storage
    storage: Arc<tokio::sync::RwLock<HashMap<u32, ProcessedIssue>>>,
}

impl VectorStore {
    pub async fn new(_data_dir: &str) -> Result<Self> {
        // Mock implementation - use in-memory storage
        let storage = Arc::new(tokio::sync::RwLock::new(HashMap::new()));
        
        Ok(Self {
            storage,
        })
    }

    async fn _ensure_collection_exists(&self) -> Result<()> {
        // Mock implementation - no-op
        tracing::info!("Mock collection ready");
        Ok(())
    }

    pub async fn store_issue(&self, issue: &IssueData, embedding: &[f32]) -> Result<()> {
        let processed_issue = ProcessedIssue {
            issue: issue.clone(),
            embedding: embedding.to_vec(),
            verifications: vec![],
        };
        
        let mut storage = self.storage.write().await;
        storage.insert(issue.issue_number, processed_issue);
        
        tracing::debug!("Stored issue #{} in mock vector store", issue.issue_number);
        Ok(())
    }

    pub async fn store_issue_with_verifications(
        &self,
        issue: &IssueData,
        embedding: &[f32],
        verifications: &[LLMVerification],
    ) -> Result<()> {
        let processed_issue = ProcessedIssue {
            issue: issue.clone(),
            embedding: embedding.to_vec(),
            verifications: verifications.to_vec(),
        };
        
        let mut storage = self.storage.write().await;
        storage.insert(issue.issue_number, processed_issue);
        
        tracing::debug!("Stored issue #{} with {} verifications in mock vector store", 
            issue.issue_number, verifications.len());
        Ok(())
    }

    pub async fn search_similar(&self, _embedding: &[f32], limit: usize) -> Result<Vec<ProcessedIssue>> {
        let storage = self.storage.read().await;
        let mut results = Vec::new();
        
        // Mock similarity search - return all stored issues
        for (_, processed_issue) in storage.iter().take(limit) {
            results.push(processed_issue.clone());
        }
        
        Ok(results)
    }

    pub async fn is_empty(&self) -> Result<bool> {
        let storage = self.storage.read().await;
        Ok(storage.is_empty())
    }

    pub async fn count(&self) -> Result<usize> {
        let storage = self.storage.read().await;
        Ok(storage.len())
    }

    pub async fn get_highest_issue_number(&self) -> Result<Option<u32>> {
        let storage = self.storage.read().await;
        Ok(storage.keys().max().copied())
    }
}
