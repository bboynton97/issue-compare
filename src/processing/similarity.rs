use std::collections::HashSet;

use crate::{
    config::Config,
    models::IssueData,
};

pub struct SimilarityCalculator {
    config: Config,
}

impl SimilarityCalculator {
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    pub fn calculate_composite_score(
        &self,
        current_issue: &IssueData,
        candidate: &IssueData,
        text_similarity: f32,
    ) -> f32 {
        let label_score = self.calculate_label_similarity(&current_issue.labels, &candidate.labels);
        let reference_score = self.calculate_reference_similarity(&current_issue.body, &candidate.body);

        let composite_score = 
            text_similarity * self.config.similarity.weights.text +
            label_score * self.config.similarity.weights.labels +
            reference_score * self.config.similarity.weights.references;

        composite_score
    }

    pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
        if a.len() != b.len() {
            return 0.0;
        }

        let dot_product: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
        let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
        let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();

        if norm_a == 0.0 || norm_b == 0.0 {
            return 0.0;
        }

        dot_product / (norm_a * norm_b)
    }

    fn calculate_label_similarity(&self, labels1: &[String], labels2: &[String]) -> f32 {
        let set1: HashSet<&String> = labels1.iter().collect();
        let set2: HashSet<&String> = labels2.iter().collect();

        let intersection = set1.intersection(&set2).count();
        let union = set1.union(&set2).count();

        if union == 0 {
            0.0
        } else {
            intersection as f32 / union as f32
        }
    }

    fn calculate_reference_similarity(&self, body1: &str, body2: &str) -> f32 {
        // Extract issue numbers from both bodies
        let refs1 = self.extract_issue_references(body1);
        let refs2 = self.extract_issue_references(body2);

        if refs1.is_empty() && refs2.is_empty() {
            return 0.0;
        }

        let intersection = refs1.intersection(&refs2).count();
        let union = refs1.union(&refs2).count();

        intersection as f32 / union as f32
    }

    fn extract_issue_references(&self, text: &str) -> HashSet<u32> {
        let mut references = HashSet::new();
        
        // Look for patterns like #123, issue #123, etc.
        for word in text.split_whitespace() {
            if word.starts_with('#') {
                if let Ok(num) = word[1..].parse::<u32>() {
                    references.insert(num);
                }
            } else if word.starts_with("issue") && word.len() > 5 {
                if let Ok(num) = word[5..].parse::<u32>() {
                    references.insert(num);
                }
            }
        }

        references
    }
}
