use issue_duplicate_detector::processing::SimilarityCalculator;
use issue_duplicate_detector::{config::Config, models::IssueData};
use chrono::Utc;

#[tokio::test]
async fn test_similarity_calculation() {
    let config = Config::load().unwrap();
    let calc = SimilarityCalculator::new(config);
    
    let issue1 = IssueData {
        issue_number: 1,
        title: "Bug in authentication".to_string(),
        body: "Users cannot log in".to_string(),
        labels: vec!["bug".to_string(), "auth".to_string()],
        state: "open".to_string(),
        author: "user1".to_string(),
        created_at: Utc::now(),
        repo: "test/repo".to_string(),
        url: "https://github.com/test/repo/issues/1".to_string(),
    };
    
    let issue2 = IssueData {
        issue_number: 2,
        title: "Login issues".to_string(),
        body: "Authentication not working".to_string(),
        labels: vec!["bug".to_string(), "auth".to_string()],
        state: "open".to_string(),
        author: "user2".to_string(),
        created_at: Utc::now(),
        repo: "test/repo".to_string(),
        url: "https://github.com/test/repo/issues/2".to_string(),
    };
    
    let text_similarity = 0.8; // Mock similarity
    let score = calc.calculate_composite_score(&issue1, &issue2, text_similarity);
    
    assert!(score > 0.0);
    assert!(score <= 1.0);
}

#[test]
fn test_cosine_similarity() {
    let vec1 = vec![1.0, 2.0, 3.0];
    let vec2 = vec![1.0, 2.0, 3.0];
    
    let similarity = SimilarityCalculator::cosine_similarity(&vec1, &vec2);
    assert!((similarity - 1.0).abs() < 0.001); // Should be 1.0 for identical vectors
    
    let vec3 = vec![0.0, 0.0, 0.0];
    let similarity_zero = SimilarityCalculator::cosine_similarity(&vec1, &vec3);
    assert_eq!(similarity_zero, 0.0);
}
