use algorithms::learning::rag::{RagPipeline, Recommender};

#[test]
fn rag_hybrid_retrieval_ranks_relevant_chunk_first() {
    let rag = RagPipeline::demo_corpus();
    let ans = rag.query("How does XPBD keep rope stiffness invariant?", 0.6, 3);
    assert_eq!(ans.hits.len(), 3);
    assert!(ans.hits[0].text.contains("XPBD"));
    assert!(ans.answer.contains("[1]"));

    let fft_ans = rag.query("2D FFT spatial frequencies", 0.0, 2);
    assert!(fft_ans.hits[0].text.contains("FFT"));
}

#[test]
fn recommender_returns_unrated_items_with_scores_in_range() {
    let rec = Recommender::demo();
    let maya = rec.recommend(0, "user-cf", 0.3);
    assert!(!maya.is_empty());
    assert!(maya.iter().all(|r| r.score >= 0.0 && r.score <= 5.0));
    assert!(maya.iter().all(|r| rec.ratings[0][r.item_idx] == 0.0));

    let item_cf = rec.recommend(1, "item-cf", 0.4);
    assert!(!item_cf.is_empty());
    assert!(item_cf[0].score >= item_cf.last().unwrap().score);
}
