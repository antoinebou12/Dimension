//! Zero-dependency hybrid Retrieval-Augmented Generation (RAG) and Recommender systems.
//!
//! Combines BM25 lexical scoring with TF-IDF cosine similarity for document chunk retrieval,
//! and blends user/item collaborative filtering with content-tag cosine similarity.

use std::collections::{BTreeMap, BTreeSet};

/// One searchable text chunk in [`RagPipeline`].
#[derive(Debug, Clone)]
pub struct RagChunk {
    /// Stable chunk identifier.
    pub id: usize,
    /// Source document title.
    pub title: String,
    /// Raw chunk text.
    pub text: String,
    /// Lowercased word tokens.
    tokens: Vec<String>,
    /// Term frequencies inside this chunk.
    tf: BTreeMap<String, usize>,
}

/// One ranked retrieval hit returned by [`RagPipeline::query`].
#[derive(Debug, Clone)]
pub struct RetrievalHit {
    /// Chunk identifier.
    pub id: usize,
    /// Document title.
    pub title: String,
    /// Chunk text.
    pub text: String,
    /// Normalized BM25 score component.
    pub bm25_score: f64,
    /// TF-IDF cosine similarity component.
    pub tfidf_score: f64,
    /// Blended hybrid score.
    pub hybrid_score: f64,
    /// Matched query terms present in this chunk.
    pub matched_terms: Vec<String>,
}

/// Full grounded RAG answer bundle with citations and ranked chunks.
#[derive(Debug, Clone)]
pub struct RagAnswer {
    /// Extractive grounded answer assembled from top retrieved sentences.
    pub answer: String,
    /// Top ranked retrieval hits.
    pub hits: Vec<RetrievalHit>,
    /// Blend weight `alpha_bm25` used (`1.0` = pure BM25, `0.0` = pure TF-IDF cosine).
    pub alpha_bm25: f64,
}

fn tokenize(text: &str) -> Vec<String> {
    let stop: [&str; 19] = [
        "the", "and", "for", "with", "that", "this", "from", "are", "was", "were", "into", "over",
        "its", "can", "use", "how", "what", "does", "keep",
    ];
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| w.len() >= 2 && !stop.contains(&w.as_str()))
        .collect()
}

/// Hybrid BM25 + TF-IDF cosine Retrieval-Augmented Generation pipeline.
#[derive(Debug, Clone)]
pub struct RagPipeline {
    /// Indexed text chunks.
    pub chunks: Vec<RagChunk>,
    /// Document frequency per term.
    df: BTreeMap<String, usize>,
    /// Average chunk length in tokens.
    avg_len: f64,
}

impl RagPipeline {
    /// Builds a pipeline from `(title, text)` pairs split into concise chunks.
    #[must_use]
    pub fn from_documents(docs: &[(&str, &str)]) -> Self {
        let mut chunks = Vec::new();
        let mut df: BTreeMap<String, usize> = BTreeMap::new();
        let mut total_len = 0usize;

        for (title, body) in docs {
            for part in body.split('\n').map(str::trim).filter(|s| !s.is_empty()) {
                let tokens = tokenize(part);
                if tokens.is_empty() {
                    continue;
                }
                let mut tf: BTreeMap<String, usize> = BTreeMap::new();
                for tok in &tokens {
                    *tf.entry(tok.clone()).or_insert(0) += 1;
                }
                for term in tf.keys() {
                    *df.entry(term.clone()).or_insert(0) += 1;
                }
                total_len += tokens.len();
                chunks.push(RagChunk {
                    id: chunks.len(),
                    title: (*title).to_owned(),
                    text: part.to_owned(),
                    tokens,
                    tf,
                });
            }
        }

        let avg_len = if chunks.is_empty() {
            1.0
        } else {
            total_len as f64 / chunks.len() as f64
        };
        Self {
            chunks,
            df,
            avg_len,
        }
    }

    /// Default mini knowledge base covering Dimension physics, graphics, and networking topics.
    #[must_use]
    pub fn demo_corpus() -> Self {
        Self::from_documents(&[
            (
                "Physics Solvers",
                "XPBD adds scaled compliance alpha divided by dt squared so rope stiffness stays invariant when solver iterations change.\nClassic PBD applies raw stiffness each iteration, so increasing iterations makes constraints artificially stiffer.\nConjugate Residual minimizes the residual norm monotonically and solves symmetric indefinite saddle-point KKT systems where Conjugate Gradient diverges.",
            ),
            (
                "Contact & Friction",
                "Offset Geometric Contact assigns each vertex a safe ball of radius 0.45 times the minimum gap so threads never cross or penetrate.\nLubrication obeys the 1D Reynolds wedge equation where fluid pressure supports load and lowers friction along the Stribeck curve.\nArchard wear removes material volume proportional to normal load, sliding distance, and inversely proportional to hardness.",
            ),
            (
                "Rendering & Signals",
                "2D FFT transforms an image into spatial frequencies where low frequencies store smooth shading and high frequencies store crisp edges.\nWavelet denoising applies soft thresholding to Haar detail coefficients to remove high-frequency hiss while preserving sharp transients.\nParallax occlusion mapping ray-marches a height field along the view ray inside a fragment shader to create rugged depth on flat quads.",
            ),
            (
                "Networks & Spatial",
                "UDP sends independent datagrams without head-of-line blocking, making it ideal for real-time games and voice streams.\nBitTorrent swarms pair rarest-first piece selection with tit-for-tat unchoking to keep download bandwidth balanced across peers.\nMultigrid broadphase hashes mixed-size bounding boxes into power-of-two levels so large and small objects avoid unnecessary checks.",
            ),
        ])
    }

    fn idf(&self, term: &str) -> f64 {
        let n = self.chunks.len() as f64;
        let doc_freq = self.df.get(term).copied().unwrap_or(0) as f64;
        ((n - doc_freq + 0.5) / (doc_freq + 0.5) + 1.0).ln()
    }

    /// Retrieves `top_k` chunks and builds an extractive answer with citations.
    #[must_use]
    pub fn query(&self, question: &str, alpha_bm25: f64, top_k: usize) -> RagAnswer {
        let alpha = alpha_bm25.clamp(0.0, 1.0);
        let q_tokens = tokenize(question);
        let k_limit = top_k.clamp(1, self.chunks.len().max(1));

        let mut q_tf: BTreeMap<String, usize> = BTreeMap::new();
        for tok in &q_tokens {
            *q_tf.entry(tok.clone()).or_insert(0) += 1;
        }
        let q_norm = q_tf
            .iter()
            .map(|(t, c)| {
                let w = (*c as f64) * self.idf(t);
                w * w
            })
            .sum::<f64>()
            .sqrt()
            .max(1e-12);

        let k1 = 1.5;
        let b = 0.75;
        let mut scored: Vec<RetrievalHit> = Vec::with_capacity(self.chunks.len());
        let mut max_bm25 = 0.0_f64;

        for ch in &self.chunks {
            let dl = ch.tokens.len() as f64;
            let mut bm25 = 0.0_f64;
            let mut dot = 0.0_f64;
            let mut matched = Vec::new();
            let mut seen = BTreeSet::new();

            for tok in &q_tokens {
                if !seen.insert(tok.clone()) {
                    continue;
                }
                if let Some(&freq) = ch.tf.get(tok) {
                    let idf = self.idf(tok);
                    let tf_f = freq as f64;
                    bm25 +=
                        idf * (tf_f * (k1 + 1.0)) / (tf_f + k1 * (1.0 - b + b * dl / self.avg_len));
                    let qw = (*q_tf.get(tok).unwrap_or(&1) as f64) * idf;
                    let dw = tf_f * idf;
                    dot += qw * dw;
                    matched.push(tok.clone());
                }
            }
            let d_norm = ch
                .tf
                .iter()
                .map(|(t, c)| {
                    let w = (*c as f64) * self.idf(t);
                    w * w
                })
                .sum::<f64>()
                .sqrt()
                .max(1e-12);
            let tfidf = (dot / (q_norm * d_norm)).clamp(0.0, 1.0);
            max_bm25 = max_bm25.max(bm25);
            scored.push(RetrievalHit {
                id: ch.id,
                title: ch.title.clone(),
                text: ch.text.clone(),
                bm25_score: bm25,
                tfidf_score: tfidf,
                hybrid_score: 0.0,
                matched_terms: matched,
            });
        }

        let norm_div = max_bm25.max(1e-9);
        for hit in &mut scored {
            let bm25_norm = hit.bm25_score / norm_div;
            hit.hybrid_score = alpha * bm25_norm + (1.0 - alpha) * hit.tfidf_score;
        }
        scored.sort_by(|x, y| y.hybrid_score.total_cmp(&x.hybrid_score));
        scored.truncate(k_limit);

        let answer = if scored.is_empty() || scored[0].hybrid_score < 1e-4 {
            "No matching chunks found in the local corpus. Try a term like XPBD, FFT, UDP, or BitTorrent.".to_owned()
        } else {
            scored
                .iter()
                .enumerate()
                .filter(|(i, h)| *i == 0 || h.hybrid_score > 0.28)
                .map(|(i, h)| format!("{} [{}]", h.text, i + 1))
                .collect::<Vec<_>>()
                .join(" ")
        };

        RagAnswer {
            answer,
            hits: scored,
            alpha_bm25: alpha,
        }
    }
}

/// One recommendation entry returned by [`Recommender::recommend`].
#[derive(Debug, Clone)]
pub struct RecItem {
    /// Item index.
    pub item_idx: usize,
    /// Item label.
    pub title: String,
    /// Predicted affinity rating in `[0, 5]`.
    pub score: f64,
    /// Collaborative filtering contribution.
    pub cf_score: f64,
    /// Content-tag cosine contribution.
    pub content_score: f64,
    /// Short explanation naming top overlapping tags or peer.
    pub reason: String,
}

/// Hybrid collaborative + content-based recommender over a compact user-item matrix.
#[derive(Debug, Clone)]
pub struct Recommender {
    /// User labels.
    pub users: Vec<&'static str>,
    /// Item labels.
    pub items: Vec<&'static str>,
    /// Sparse-friendly dense ratings (`0.0` = unrated, `1.0..=5.0` = rated).
    pub ratings: Vec<Vec<f64>>,
    /// Binary tag vectors per item for content similarity.
    pub tags: Vec<Vec<f64>>,
}

fn cosine(a: &[f64], b: &[f64]) -> f64 {
    let mut dot = 0.0;
    let mut na = 0.0;
    let mut nb = 0.0;
    for (&x, &y) in a.iter().zip(b) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na < 1e-12 || nb < 1e-12 {
        0.0
    } else {
        dot / (na.sqrt() * nb.sqrt())
    }
}

impl Recommender {
    /// Built-in Dimension demo recommender (`5` users x `7` algorithms).
    #[must_use]
    pub fn demo() -> Self {
        Self {
            users: vec![
                "Maya (Physics)",
                "Leo (Graphics)",
                "Nora (ML)",
                "Sam (Systems)",
                "Kai (Games)",
            ],
            items: vec![
                "XPBD Chains",
                "Reynolds Oil",
                "2D FFT Filter",
                "Audio Wavelet",
                "RAG Hybrid",
                "BitTorrent",
                "Mini-Chess AB",
            ],
            // Rows: users, Cols: items (0.0 means unrated / candidate for recommendation).
            ratings: vec![
                vec![5.0, 5.0, 0.0, 1.0, 0.0, 2.0, 3.0],
                vec![2.0, 1.0, 5.0, 5.0, 3.0, 0.0, 0.0],
                vec![0.0, 1.0, 4.0, 3.0, 5.0, 2.0, 0.0],
                vec![3.0, 0.0, 2.0, 2.0, 4.0, 5.0, 4.0],
                vec![5.0, 4.0, 0.0, 0.0, 2.0, 3.0, 5.0],
            ],
            // Tag dims: [physics, signal, ml, network, search]
            tags: vec![
                vec![1.0, 0.0, 0.0, 0.0, 0.2],
                vec![1.0, 0.2, 0.0, 0.0, 0.0],
                vec![0.0, 1.0, 0.3, 0.0, 0.0],
                vec![0.0, 1.0, 0.2, 0.0, 0.0],
                vec![0.0, 0.2, 1.0, 0.2, 0.8],
                vec![0.0, 0.0, 0.0, 1.0, 0.4],
                vec![0.1, 0.0, 0.4, 0.0, 1.0],
            ],
        }
    }

    /// Recommends unrated items for `user_idx` using `mode` (`"user-cf"`, `"item-cf"`, or `"content"` blend).
    #[must_use]
    pub fn recommend(&self, user_idx: usize, mode: &str, content_weight: f64) -> Vec<RecItem> {
        let u = user_idx.min(self.users.len() - 1);
        let cw = content_weight.clamp(0.0, 1.0);
        let n_items = self.items.len();

        // Build user content profile from positively rated items.
        let tag_dim = self.tags[0].len();
        let mut profile = vec![0.0; tag_dim];
        let mut rating_sum = 0.0;
        for (j, &r) in self.ratings[u].iter().enumerate() {
            if r > 0.0 {
                rating_sum += r;
                for d in 0..tag_dim {
                    profile[d] += r * self.tags[j][d];
                }
            }
        }
        if rating_sum > 0.0 {
            for v in &mut profile {
                *v /= rating_sum;
            }
        }

        let mut recs = Vec::new();
        for target_item in 0..n_items {
            if self.ratings[u][target_item] > 0.0 {
                continue;
            }
            let (cf, reason) = if mode == "item-cf" {
                let mut num = 0.0;
                let mut den = 0.0;
                let col_target: Vec<f64> =
                    self.ratings.iter().map(|row| row[target_item]).collect();
                let mut best_ref = (0usize, -1.0_f64);
                for ref_item in 0..n_items {
                    let r = self.ratings[u][ref_item];
                    if r <= 0.0 || ref_item == target_item {
                        continue;
                    }
                    let col_ref: Vec<f64> = self.ratings.iter().map(|row| row[ref_item]).collect();
                    let sim = cosine(&col_target, &col_ref);
                    if sim > 0.0 {
                        num += sim * r;
                        den += sim;
                        if sim > best_ref.1 {
                            best_ref = (ref_item, sim);
                        }
                    }
                }
                let val = if den > 1e-9 { num / den } else { 2.5 };
                (val, format!("Similar to {}", self.items[best_ref.0]))
            } else {
                let mut num = 0.0;
                let mut den = 0.0;
                let mut best_peer = (0usize, -1.0_f64);
                for other in 0..self.users.len() {
                    if other == u || self.ratings[other][target_item] <= 0.0 {
                        continue;
                    }
                    let sim = cosine(&self.ratings[u], &self.ratings[other]);
                    if sim > 0.0 {
                        num += sim * self.ratings[other][target_item];
                        den += sim;
                        if sim > best_peer.1 {
                            best_peer = (other, sim);
                        }
                    }
                }
                let val = if den > 1e-9 { num / den } else { 2.5 };
                (val, format!("Nearest peer: {}", self.users[best_peer.0]))
            };
            let content_sim = cosine(&profile, &self.tags[target_item]);
            let content_rating = 1.0 + 4.0 * content_sim;
            let blended = (1.0 - cw) * cf + cw * content_rating;
            recs.push(RecItem {
                item_idx: target_item,
                title: self.items[target_item].to_owned(),
                score: blended.clamp(0.0, 5.0),
                cf_score: cf.clamp(0.0, 5.0),
                content_score: content_rating.clamp(0.0, 5.0),
                reason,
            });
        }
        recs.sort_by(|a, b| b.score.total_cmp(&a.score));
        recs
    }
}
