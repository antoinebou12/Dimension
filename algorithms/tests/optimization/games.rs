use algorithms::optimization::games::{ChessMove, MiniChess};

#[test]
fn skipping_never_changes_the_result() {
    for preset in ["start", "fork", "mate"] {
        let mut game = MiniChess::preset(preset);
        // Also positions a few moves later, where Black is to move.
        for _ in 0..3 {
            let found = game.search(3);
            assert!(found.nodes_ab < found.nodes_raw, "{preset}");
            // Without skipping: the best of all answers to each move, one level less deep.
            let best = game
                .legal_moves()
                .into_iter()
                .map(|step| game.apply(step).search(2).score);
            let plain = if game.white_to_move {
                best.max()
            } else {
                best.min()
            };
            assert_eq!(Some(found.score), plain, "{preset}");
            game = game.apply(found.best_move.unwrap());
        }
    }
}

#[test]
fn looking_further_ahead_finds_the_better_move() {
    let best = |preset: &str, depth: u8| MiniChess::preset(preset).search(depth).best_move;
    let step = |from, to| Some(ChessMove { from, to });
    // One move ahead, the knight takes a pawn. Three moves ahead, it attacks king and rook.
    assert_eq!(best("fork", 1), step(18, 9));
    assert_eq!(best("fork", 3), step(18, 11));
    // One move ahead, the queen takes the rook. Three moves ahead, it wins the game.
    assert_eq!(best("mate", 1), step(9, 24));
    let mut game = MiniChess::preset("mate");
    for _ in 0..3 {
        let found = game.search(3);
        assert!(found.score >= 20_000);
        game = game.apply(found.best_move.unwrap());
    }
    // The king is gone, so nobody moves any more.
    assert_eq!(game.search(3).best_move, None);
}
