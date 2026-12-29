//! WASM bindings for hybrid RAG (BM25 + TF-IDF cosine) and Recommender systems.

use algorithms::learning::rag::{RagPipeline, Recommender};
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

fn json_escape(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
}

/// Runs hybrid BM25 + TF-IDF cosine retrieval and returns JSON with ranked chunks and citations.
#[wasm_bindgen(js_name = ragQueryJson)]
#[must_use]
pub fn rag_query_json(question: &str, alpha_bm25: f64, top_k: usize) -> String {
    let rag = RagPipeline::demo_corpus();
    let ans = rag.query(question, alpha_bm25, top_k);
    let mut out = String::with_capacity(2048);
    out.push_str("{\"answer\":\"");
    json_escape(&mut out, &ans.answer);
    out.push_str("\",\"hits\":[");
    for (i, h) in ans.hits.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"title\":\"");
        json_escape(&mut out, &h.title);
        out.push_str("\",\"text\":\"");
        json_escape(&mut out, &h.text);
        let _ = write!(
            out,
            "\",\"bm25\":{:.3},\"tfidf\":{:.3},\"score\":{:.3},\"terms\":[",
            h.bm25_score, h.tfidf_score, h.hybrid_score
        );
        for (ti, t) in h.matched_terms.iter().enumerate() {
            if ti > 0 {
                out.push(',');
            }
            out.push('"');
            json_escape(&mut out, t);
            out.push('"');
        }
        out.push_str("]}");
    }
    out.push_str("]}");
    out
}

/// Computes hybrid collaborative + content-based recommendations for a demo user as JSON.
#[wasm_bindgen(js_name = recommendJson)]
#[must_use]
pub fn recommend_json(user_idx: usize, mode: &str, content_weight: f64) -> String {
    let rec = Recommender::demo();
    let u = user_idx.min(rec.users.len() - 1);
    let items = rec.recommend(u, mode, content_weight);
    let mut out = String::with_capacity(2048);
    out.push_str("{\"users\":[");
    for (i, name) in rec.users.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "\"{name}\"");
    }
    out.push_str("],\"items\":[");
    for (i, name) in rec.items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "\"{name}\"");
    }
    out.push_str("],\"ratings\":[");
    for (r_i, row) in rec.ratings.iter().enumerate() {
        if r_i > 0 {
            out.push(',');
        }
        out.push('[');
        for (c_i, &v) in row.iter().enumerate() {
            if c_i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{v:.0}");
        }
        out.push(']');
    }
    out.push_str("],\"recs\":[");
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"title\":\"");
        json_escape(&mut out, &it.title);
        out.push_str("\",\"reason\":\"");
        json_escape(&mut out, &it.reason);
        let _ = write!(
            out,
            "\",\"score\":{:.2},\"cf\":{:.2},\"content\":{:.2}}}",
            it.score, it.cf_score, it.content_score
        );
    }
    out.push_str("]}");
    out
}
