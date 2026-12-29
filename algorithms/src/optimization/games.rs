//! Zero-dependency game-tree search: 5x5 Gardner Mini-Chess (alpha-beta pruning) and Sudoku (MRV).

/// Signed piece code on the 5x5 Mini-Chess board (`> 0` = White, `< 0` = Black).
/// `1` Pawn, `2` Knight, `3` Bishop, `4` Rook, `5` Queen, `6` King.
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
    /// Nodes visited without pruning (for comparison when depth <= 3).
    pub nodes_raw: usize,
}

/// 5x5 Gardner Mini-Chess position and minimax alpha-beta search.
#[derive(Debug, Clone)]
pub struct MiniChess {
    /// Row-major 5x5 board (`row 0` = Black back rank, `row 4` = White back rank).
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
    /// Loads a named preset (`"start"`, `"fork-tactic"`, or `"mate-in-2"`).
    #[must_use]
    pub fn preset(name: &str) -> Self {
        let board = match name {
            "fork-tactic" => [
                -4, 0, -6, 0, 0, //
                -1, 0, -1, 0, -1, //
                0, 0, 2, 0, 0, //
                1, 0, 0, 0, 1, //
                0, 0, 6, 4, 0,
            ],
            "mate-in-2" => [
                0, 0, -6, 0, 0, //
                0, 0, 0, -1, 0, //
                0, 5, 0, 0, 0, //
                0, 0, 4, 0, 0, //
                0, 0, 6, 0, 0,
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

    fn has_king(&self, white: bool) -> bool {
        let target = if white { 6 } else { -6 };
        self.board.contains(&target)
    }

    fn negamax_ab(&self, depth: u8, mut alpha: i32, beta: i32, nodes: &mut usize) -> i32 {
        *nodes += 1;
        if !self.has_king(true) {
            return if self.white_to_move {
                -20_000 - i32::from(depth)
            } else {
                20_000 + i32::from(depth)
            };
        }
        if !self.has_king(false) {
            return if self.white_to_move {
                20_000 + i32::from(depth)
            } else {
                -20_000 - i32::from(depth)
            };
        }
        if depth == 0 {
            let s = self.evaluate();
            return if self.white_to_move { s } else { -s };
        }
        let mut best = i32::MIN + 1;
        for mv in self.legal_moves() {
            let val = -self.apply(mv).negamax_ab(depth - 1, -beta, -alpha, nodes);
            if val > best {
                best = val;
            }
            if val > alpha {
                alpha = val;
            }
            if alpha >= beta {
                break;
            }
        }
        best
    }

    fn negamax_raw(&self, depth: u8, nodes: &mut usize) -> i32 {
        *nodes += 1;
        if !self.has_king(true) {
            return if self.white_to_move {
                -20_000 - i32::from(depth)
            } else {
                20_000 + i32::from(depth)
            };
        }
        if !self.has_king(false) {
            return if self.white_to_move {
                20_000 + i32::from(depth)
            } else {
                -20_000 - i32::from(depth)
            };
        }
        if depth == 0 {
            let s = self.evaluate();
            return if self.white_to_move { s } else { -s };
        }
        let mut best = i32::MIN + 1;
        for mv in self.legal_moves() {
            let val = -self.apply(mv).negamax_raw(depth - 1, nodes);
            if val > best {
                best = val;
            }
        }
        best
    }

    /// Searches to `depth` (`1..=4`, default `3`) and compares alpha-beta vs unpruned node count.
    #[must_use]
    pub fn search(&self, depth: u8) -> SearchResult {
        let d = depth.clamp(1, 4);
        let mut nodes_ab = 0usize;
        let mut best_move = None;
        let mut best_val = i32::MIN + 1;
        let mut alpha = i32::MIN + 1;
        let beta = i32::MAX - 1;

        for mv in self.legal_moves() {
            let val = -self
                .apply(mv)
                .negamax_ab(d - 1, -beta, -alpha, &mut nodes_ab);
            if val > best_val {
                best_val = val;
                best_move = Some(mv);
            }
            if val > alpha {
                alpha = val;
            }
        }

        let mut nodes_raw = 0usize;
        if d <= 3 {
            let _ = self.negamax_raw(d, &mut nodes_raw);
        }

        let score = if self.white_to_move {
            best_val
        } else {
            -best_val
        };
        SearchResult {
            best_move,
            score,
            nodes_ab,
            nodes_raw,
        }
    }
}

/// Solution report returned by [`solve_sudoku`].
#[derive(Debug, Clone)]
pub struct SudokuResult {
    /// Solved 9x9 board (`1..=9`), or original if unsolvable.
    pub board: [u8; 81],
    /// True if a valid solution was found.
    pub solved: bool,
    /// Search nodes explored.
    pub nodes: usize,
    /// Backtrack steps taken.
    pub backtracks: usize,
}

/// Returns one of three classic Sudoku presets (`"easy"`, `"medium"`, `"hard"`).
#[must_use]
pub fn sudoku_preset(name: &str) -> [u8; 81] {
    match name {
        "hard" => [
            8, 0, 0, 0, 0, 0, 0, 0, 0, //
            0, 0, 3, 6, 0, 0, 0, 0, 0, //
            0, 7, 0, 0, 9, 0, 2, 0, 0, //
            0, 5, 0, 0, 0, 7, 0, 0, 0, //
            0, 0, 0, 0, 4, 5, 7, 0, 0, //
            0, 0, 0, 1, 0, 0, 0, 3, 0, //
            0, 0, 1, 0, 0, 0, 0, 6, 8, //
            0, 0, 8, 5, 0, 0, 0, 1, 0, //
            0, 9, 0, 0, 0, 0, 4, 0, 0,
        ],
        "medium" => [
            0, 0, 0, 2, 6, 0, 7, 0, 1, //
            6, 8, 0, 0, 7, 0, 0, 9, 0, //
            1, 9, 0, 0, 0, 4, 5, 0, 0, //
            8, 2, 0, 1, 0, 0, 0, 4, 0, //
            0, 0, 4, 6, 0, 2, 9, 0, 0, //
            0, 5, 0, 0, 0, 3, 0, 2, 8, //
            0, 0, 9, 3, 0, 0, 0, 7, 4, //
            0, 4, 0, 0, 5, 0, 0, 3, 6, //
            7, 0, 3, 0, 1, 8, 0, 0, 0,
        ],
        _ => [
            5, 3, 0, 0, 7, 0, 0, 0, 0, //
            6, 0, 0, 1, 9, 5, 0, 0, 0, //
            0, 9, 8, 0, 0, 0, 0, 6, 0, //
            8, 0, 0, 0, 6, 0, 0, 0, 3, //
            4, 0, 0, 8, 0, 3, 0, 0, 1, //
            7, 0, 0, 0, 2, 0, 0, 0, 6, //
            0, 6, 0, 0, 0, 0, 2, 8, 0, //
            0, 0, 0, 4, 1, 9, 0, 0, 5, //
            0, 0, 0, 0, 8, 0, 0, 7, 9,
        ],
    }
}

fn candidate_mask(board: &[u8; 81], idx: usize) -> u16 {
    let r = idx / 9;
    let c = idx % 9;
    let br = (r / 3) * 3;
    let bc = (c / 3) * 3;
    let mut used = 0_u16;
    for k in 0..9 {
        used |= 1 << board[r * 9 + k];
        used |= 1 << board[k * 9 + c];
        used |= 1 << board[(br + k / 3) * 9 + (bc + k % 3)];
    }
    (!used) & 0x03FE // bits 1..=9
}

fn sudoku_dfs(board: &mut [u8; 81], nodes: &mut usize, backtracks: &mut usize) -> bool {
    *nodes += 1;
    // Choose empty cell with Minimum Remaining Values (MRV).
    let mut best_idx = None;
    let mut best_mask = 0_u16;
    let mut best_count = 10_u32;

    for idx in 0..81 {
        if board[idx] != 0 {
            continue;
        }
        let mask = candidate_mask(board, idx);
        let cnt = mask.count_ones();
        if cnt == 0 {
            return false;
        }
        if cnt < best_count {
            best_count = cnt;
            best_mask = mask;
            best_idx = Some(idx);
            if cnt == 1 {
                break;
            }
        }
    }

    let Some(idx) = best_idx else {
        return true;
    };
    for digit in 1..=9_u8 {
        if (best_mask & (1 << digit)) != 0 {
            board[idx] = digit;
            if sudoku_dfs(board, nodes, backtracks) {
                return true;
            }
            board[idx] = 0;
            *backtracks += 1;
        }
    }
    false
}

/// Solves a 9x9 Sudoku puzzle using MRV constraint propagation + backtracking.
#[must_use]
pub fn solve_sudoku(grid: &[u8; 81]) -> SudokuResult {
    let mut board = *grid;
    let mut nodes = 0usize;
    let mut backtracks = 0usize;
    let solved = sudoku_dfs(&mut board, &mut nodes, &mut backtracks);
    SudokuResult {
        board,
        solved,
        nodes,
        backtracks,
    }
}
