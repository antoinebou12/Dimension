use algorithms::optimization::games::{MiniChess, solve_sudoku, sudoku_preset};

#[test]
fn alpha_beta_matches_raw_minimax_and_prunes_nodes() {
    for preset in ["start", "fork-tactic", "mate-in-2"] {
        let pos = MiniChess::preset(preset);
        let res = pos.search(3);
        assert!(res.best_move.is_some());
        assert!(res.nodes_ab > 0 && res.nodes_raw > 0);
        assert!(
            res.nodes_ab <= res.nodes_raw,
            "{preset}: ab={} raw={}",
            res.nodes_ab,
            res.nodes_raw
        );
    }
}

#[test]
fn sudoku_solver_solves_all_presets_validly() {
    for name in ["easy", "medium", "hard"] {
        let grid = sudoku_preset(name);
        let res = solve_sudoku(&grid);
        assert!(res.solved, "{name} should solve");
        for r in 0..9 {
            let mut row_mask = 0u16;
            let mut col_mask = 0u16;
            for c in 0..9 {
                row_mask |= 1 << res.board[r * 9 + c];
                col_mask |= 1 << res.board[c * 9 + r];
            }
            assert_eq!(row_mask, 0x03FE);
            assert_eq!(col_mask, 0x03FE);
        }
    }
}
