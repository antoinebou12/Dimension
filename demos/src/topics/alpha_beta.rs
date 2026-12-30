//! Looking ahead in a game: a small tree step by step, and chess on a small board.

use algorithms::optimization::game_tree::{Event, Tree};
use algorithms::optimization::games::{ChessMove, MiniChess};
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

/// A game tree for the page. A level for the first player comes first.
#[wasm_bindgen]
pub struct GameTree(Tree);

#[wasm_bindgen]
impl GameTree {
    /// A tree from its values at the end, from left to right.
    #[wasm_bindgen(constructor)]
    pub fn new(branching: usize, leaves: Vec<i32>) -> Result<Self, JsError> {
        Tree::new(branching, leaves).map(Self).map_err(JsError::new)
    }

    /// The values at the end when each position has its best, or its worst, move first.
    pub fn sorted(&self, best_first: bool) -> Vec<i32> {
        self.0.sorted(best_first).leaves().to_vec()
    }

    /// Fewest values that a search has to read to be sure.
    #[wasm_bindgen(getter, js_name = fewestReads)]
    pub fn fewest_reads(&self) -> usize {
        self.0.fewest_reads()
    }

    /// Five numbers for each step: what happened (enter, read, better, no better, cut), the
    /// position, alpha, beta, and the best value so far.
    pub fn search(&self, skip: bool) -> Vec<i32> {
        let steps = self.0.search(skip).steps.into_iter();
        steps
            .flat_map(|step| {
                let event = match step.event {
                    Event::Enter => 0,
                    Event::Read => 1,
                    Event::Better => 2,
                    Event::NoBetter => 3,
                    Event::Cut => 4,
                };
                [event, step.node as i32, step.alpha, step.beta, step.value]
            })
            .collect()
    }
}

/// Interactive 5x5 Gardner Mini-Chess with alpha-beta pruning comparison.
#[wasm_bindgen]
pub struct MiniChessLab {
    game: MiniChess,
}

#[wasm_bindgen]
impl MiniChessLab {
    /// A position by its name: `"start"`, `"fork"` or `"mate"`.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(preset: &str) -> Self {
        Self {
            game: MiniChess::preset(preset),
        }
    }

    /// Resets the board to a preset position.
    #[wasm_bindgen(js_name = setPreset)]
    pub fn set_preset(&mut self, preset: &str) {
        self.game = MiniChess::preset(preset);
    }

    /// Applies a move if legal and returns whether it succeeded.
    #[wasm_bindgen(js_name = makeMove)]
    pub fn make_move(&mut self, from: usize, to: usize) -> bool {
        let mv = ChessMove { from, to };
        if self.game.legal_moves().contains(&mv) {
            self.game = self.game.apply(mv);
            true
        } else {
            false
        }
    }

    /// Runs alpha-beta minimax at `depth` (`1..=4`, recommended `3`), optionally playing the best move.
    #[wasm_bindgen(js_name = searchJson)]
    #[must_use]
    pub fn search_json(&mut self, depth: u8, play_best: bool) -> String {
        let res = self.game.search(depth);
        let (from, to) = res
            .best_move
            .map_or((-1_i32, -1_i32), |m| (m.from as i32, m.to as i32));
        if play_best && let Some(mv) = res.best_move {
            self.game = self.game.apply(mv);
        }
        format!(
            "{{\"from\":{from},\"to\":{to},\"score\":{},\"nodes_ab\":{},\"nodes_raw\":{},\"white\":{}}}",
            res.score, res.nodes_ab, res.nodes_raw, self.game.white_to_move
        )
    }

    /// Returns the 25-square board array as JSON.
    #[wasm_bindgen(js_name = boardJson)]
    #[must_use]
    pub fn board_json(&self) -> String {
        let mut out = String::with_capacity(160);
        let _ = write!(out, "{{\"white\":{},\"board\":[", self.game.white_to_move);
        for (i, &v) in self.game.board.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{v}");
        }
        out.push_str("]}");
        out
    }
}
