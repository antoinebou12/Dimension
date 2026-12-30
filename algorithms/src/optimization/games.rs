//! Chess on a small board of 5 x 5 squares, played by looking ahead with alpha-beta pruning.
//! [`game_tree`](super::game_tree) shows the same search step by step.

/// A move of a piece from one square to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChessMove {
    /// Source square index (`row * 5 + col`).
    pub from: usize,
    /// Destination square index (`row * 5 + col`).
    pub to: usize,
}

/// Output of minimax alpha-beta search on [`MiniChess`].
#[derive(Debug, Clone, Copy)]
pub struct SearchResult {
    /// Best legal move found.
    pub best_move: Option<ChessMove>,
    /// Evaluation score from White's perspective (centipawns).
    pub score: i32,
    /// Nodes visited with alpha-beta pruning.
    pub nodes_ab: usize,
    /// Nodes visited without pruning, for comparison.
    pub nodes_raw: usize,
}

/// 5x5 Gardner Mini-Chess position and minimax alpha-beta search.
#[derive(Debug, Clone)]
pub struct MiniChess {
    /// Row-major 5x5 board (`row 0` = Black back rank, `row 4` = White back rank). `1` is a pawn,
    /// `2` a knight, `3` a bishop, `4` a rook, `5` a queen and `6` a king. Black is negative.
    pub board: [i8; 25],
    /// True if White is to move.
    pub white_to_move: bool,
}

fn piece_value(code: i8) -> i32 {
    match code.abs() {
        1 => 100,
        2 => 300,
        3 => 320,
        4 => 500,
        5 => 900,
        6 => 10_000,
        _ => 0,
    }
}

impl MiniChess {
    /// A position by its name: `"fork"`, `"mate"`, or the start of a game for any other name.
    ///
    /// In `"fork"`, a knight can take a pawn at once, or attack the king and a rook at the same time.
    /// In `"mate"`, a queen can take a rook, or win the game.
    #[must_use]
    pub fn preset(name: &str) -> Self {
        let board = match name {
            "fork" => [
                -4, 0, -6, 0, 0, //
                0, 0, 0, -1, -1, //
                0, 0, 0, 0, 0, //
                1, 0, 0, 2, 1, //
                0, 0, 6, 0, 0,
            ],
            "mate" => [
                -6, 0, 0, 0, 0, //
                0, 0, 0, 0, 5, //
                0, 6, 0, 0, 0, //
                0, 0, 0, 0, 0, //
                0, 0, 0, 0, -4,
            ],
            _ => [
                -4, -2, -3, -5, -6, //
                -1, -1, -1, -1, -1, //
                0, 0, 0, 0, 0, //
                1, 1, 1, 1, 1, //
                4, 2, 3, 5, 6,
            ],
        };
        Self {
            board,
            white_to_move: true,
        }
    }

    /// Generates pseudo-legal moves for the active side.
    #[must_use]
    pub fn legal_moves(&self) -> Vec<ChessMove> {
        let mut moves = Vec::with_capacity(32);
        let side = if self.white_to_move { 1_i8 } else { -1_i8 };
        let in_bounds = |r: i32, c: i32| (0..5).contains(&r) && (0..5).contains(&c);

        for sq in 0..25 {
            let p = self.board[sq];
            if p * side <= 0 {
                continue;
            }
            let r = (sq / 5) as i32;
            let c = (sq % 5) as i32;
            match p.abs() {
                1 => {
                    let dr = if side > 0 { -1 } else { 1 };
                    let nr = r + dr;
                    if in_bounds(nr, c) && self.board[(nr * 5 + c) as usize] == 0 {
                        moves.push(ChessMove {
                            from: sq,
                            to: (nr * 5 + c) as usize,
                        });
                    }
                    for dc in [-1, 1] {
                        let nc = c + dc;
                        if in_bounds(nr, nc) {
                            let target = self.board[(nr * 5 + nc) as usize];
                            if target * side < 0 {
                                moves.push(ChessMove {
                                    from: sq,
                                    to: (nr * 5 + nc) as usize,
                                });
                            }
                        }
                    }
                }
                2 => {
                    for (dr, dc) in [
                        (-2, -1),
                        (-2, 1),
                        (-1, -2),
                        (-1, 2),
                        (1, -2),
                        (1, 2),
                        (2, -1),
                        (2, 1),
                    ] {
                        let (nr, nc) = (r + dr, c + dc);
                        if in_bounds(nr, nc) {
                            let t = self.board[(nr * 5 + nc) as usize];
                            if t * side <= 0 {
                                moves.push(ChessMove {
                                    from: sq,
                                    to: (nr * 5 + nc) as usize,
                                });
                            }
                        }
                    }
                }
                3..=5 => {
                    let dirs: &[(i32, i32)] = match p.abs() {
                        3 => &[(-1, -1), (-1, 1), (1, -1), (1, 1)],
                        4 => &[(-1, 0), (1, 0), (0, -1), (0, 1)],
                        _ => &[
                            (-1, -1),
                            (-1, 1),
                            (1, -1),
                            (1, 1),
                            (-1, 0),
                            (1, 0),
                            (0, -1),
                            (0, 1),
                        ],
                    };
                    for &(dr, dc) in dirs {
                        let mut nr = r + dr;
                        let mut nc = c + dc;
                        while in_bounds(nr, nc) {
                            let to = (nr * 5 + nc) as usize;
                            let t = self.board[to];
                            if t * side > 0 {
                                break;
                            }
                            moves.push(ChessMove { from: sq, to });
                            if t != 0 {
                                break;
                            }
                            nr += dr;
                            nc += dc;
                        }
                    }
                }
                6 => {
                    for dr in -1..=1 {
                        for dc in -1..=1 {
                            if dr == 0 && dc == 0 {
                                continue;
                            }
                            let (nr, nc) = (r + dr, c + dc);
                            if in_bounds(nr, nc) {
                                let t = self.board[(nr * 5 + nc) as usize];
                                if t * side <= 0 {
                                    moves.push(ChessMove {
                                        from: sq,
                                        to: (nr * 5 + nc) as usize,
                                    });
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        // Order captures first to maximize alpha-beta cutoffs.
        moves.sort_by_key(|m| -piece_value(self.board[m.to]));
        moves
    }

    /// Applies a move (auto-promoting pawns reaching the back rank to Queen) and toggles turn.
    #[must_use]
    pub fn apply(&self, mv: ChessMove) -> Self {
        let mut next = self.clone();
        let mut p = next.board[mv.from];
        next.board[mv.from] = 0;
        let to_row = mv.to / 5;
        if p == 1 && to_row == 0 {
            p = 5;
        } else if p == -1 && to_row == 4 {
            p = -5;
        }
        next.board[mv.to] = p;
        next.white_to_move = !self.white_to_move;
        next
    }

    /// Material + slight center-control evaluation from White's perspective.
    #[must_use]
    pub fn evaluate(&self) -> i32 {
        let mut score = 0_i32;
        for (sq, &p) in self.board.iter().enumerate() {
            if p == 0 {
                continue;
            }
            let r = (sq / 5) as i32;
            let c = (sq % 5) as i32;
            let center = 2 - (r - 2).abs().max((c - 2).abs());
            let val = piece_value(p) + center * 8;
            if p > 0 {
                score += val;
            } else {
                score -= val;
            }
        }
        score
    }

    /// Score of a game that is over because a king is gone. With more moves `left`, the win came
    /// earlier and counts more.
    fn over(&self, left: u8) -> Option<i32> {
        let win = 20_000 + i32::from(left);
        if !self.board.contains(&6) {
            Some(-win)
        } else if !self.board.contains(&-6) {
            Some(win)
        } else {
            None
        }
    }

    /// Score for the side to move. Without `skip`, it looks at every line of moves.
    fn look(&self, left: u8, (mut alpha, beta): (i32, i32), skip: bool, nodes: &mut usize) -> i32 {
        *nodes += 1;
        let side = if self.white_to_move { 1 } else { -1 };
        if let Some(score) = self.over(left) {
            return side * score;
        }
        if left == 0 {
            return side * self.evaluate();
        }
        let mut best = -i32::MAX;
        for step in self.legal_moves() {
            let score = -self
                .apply(step)
                .look(left - 1, (-beta, -alpha), skip, nodes);
            best = best.max(score);
            alpha = alpha.max(score);
            if skip && alpha >= beta {
                break;
            }
        }
        best
    }

    /// Looks `depth` moves ahead (`1..=4`), and counts the positions with and without skipping.
    ///
    /// If the game is over, there is no best move.
    #[must_use]
    pub fn search(&self, depth: u8) -> SearchResult {
        let depth = depth.clamp(1, 4);
        let mut found = SearchResult {
            best_move: None,
            score: 0,
            nodes_ab: 0,
            nodes_raw: 0,
        };
        if let Some(score) = self.over(depth) {
            return SearchResult { score, ..found };
        }
        let whole = (-i32::MAX, i32::MAX);
        let mut best = whole.0;
        for step in self.legal_moves() {
            let next = self.apply(step);
            let score = -next.look(depth - 1, (-whole.1, -best), true, &mut found.nodes_ab);
            if score > best {
                (best, found.best_move) = (score, Some(step));
            }
            next.look(depth - 1, whole, false, &mut found.nodes_raw);
        }
        found.score = if self.white_to_move { best } else { -best };
        found
    }
}
