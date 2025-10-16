use anyhow::Result;
use async_openai::{
    types::{ChatCompletionRequestMessage, ChatCompletionRequestUserMessageArgs, CreateChatCompletionRequestArgs},
    Client, config::OpenAIConfig,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::{
    config::Config,
    models::{IssueData, LLMVerification, SimilarityResult},
};

#[derive(Debug, Serialize, Deserialize)]
struct LLMResponse {
    is_duplicate: bool,
    confidence: u8,
    reasoning: String,
    recommendation: String,
}

pub struct LLMVerifier {
    _client: Client<OpenAIConfig>,
    config: Config,
}

impl LLMVerifier {
    pub fn new(config: Config) -> Result<Self> {
        let openai_config = OpenAIConfig::new().with_api_key(config.openai.api_key.clone());
        let client = Client::with_config(openai_config);
        Ok(Self { _client: client, config })
    }

    pub async fn verify_duplicate(
        &self,
        current_issue: &IssueData,
        candidates: &[SimilarityResult],
    ) -> Result<Vec<LLMVerification>> {
        let mut verifications = Vec::new();

        for candidate in candidates.iter().take(self.config.openai.max_candidates) {
            let verification = self.check_single_candidate(current_issue, candidate).await?;
            verifications.push(verification);
        }

        Ok(verifications)
    }

    async fn check_single_candidate(
        &self,
        current_issue: &IssueData,
        candidate: &SimilarityResult,
    ) -> Result<LLMVerification> {
        let prompt = self.build_prompt(current_issue, candidate);
        
        let _request = CreateChatCompletionRequestArgs::default()
            .model(&self.config.openai.model)
            .temperature(self.config.openai.temperature)
            .messages([ChatCompletionRequestMessage::User(
                ChatCompletionRequestUserMessageArgs::default()
                    .content(prompt)
                    .build()?,
            )])
            .build()?;

        // Mock implementation for now
        let llm_response = LLMResponse {
            is_duplicate: candidate.score > 0.8,
            confidence: (candidate.score * 100.0) as u8,
            reasoning: format!("Similarity score: {:.2}", candidate.score),
            recommendation: if candidate.score > 0.8 { "Close as duplicate".to_string() } else { "Review manually".to_string() },
        };

        Ok(LLMVerification {
            candidate_issue: candidate.issue_number,
            is_duplicate: llm_response.is_duplicate,
            confidence: llm_response.confidence,
            reasoning: llm_response.reasoning,
            recommendation: llm_response.recommendation,
            checked_at: Utc::now(),
        })
    }

    fn build_prompt(&self, current_issue: &IssueData, candidate: &SimilarityResult) -> String {
        format!(
            r#"You are an expert at detecting duplicate GitHub issues. Analyze the following two issues and determine if they are duplicates.

**Current Issue (#{}):**
Title: {}
Body: {}
Labels: {}

**Candidate Issue (#{}):**
Title: {}
Labels: {}
State: {}

Please respond with a JSON object containing:
{{
    "is_duplicate": boolean,
    "confidence": number (0-100),
    "reasoning": "detailed explanation",
    "recommendation": "action to take"
}}

Consider:
- Are they describing the same problem?
- Do they have similar root causes?
- Would fixing one resolve the other?
- Are the labels and context similar?

Respond only with valid JSON."#,
            current_issue.issue_number,
            current_issue.title,
            current_issue.body,
            current_issue.labels.join(", "),
            candidate.issue_number,
            candidate.title,
            candidate.labels.join(", "),
            candidate.state
        )
    }
}
