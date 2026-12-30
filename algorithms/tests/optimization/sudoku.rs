use algorithms::optimization::sudoku::{
    Event, Grid, Order, Outcome, conflict, parse, possible_digits, search,
};

const EASY: &str =
    "53..7.... 6..195... .98....6. 8...6...3 4..8.3..1 7...2...6 .6....28. ...419..5 ....8..79";
const HARD: &str =
    "8........ ..36..... .7..9.2.. .5...7... ....457.. ...1...3. ..1....68 ..85...1. .9....4..";
const ORDERS: [Order; 2] = [Order::FewestDigits, Order::RowByRow];

fn grid(text: &str) -> Grid {
    parse(text).unwrap()
}

fn filled(grid: &Grid) -> usize {
    grid.iter().filter(|&&digit| digit != 0).count()
}

#[test]
fn both_orders_find_the_same_solution_and_keep_the_given_digits() {
    for text in [EASY, HARD] {
        let given = grid(text);
        let [a, b] = ORDERS.map(|order| search(&given, order, 0, 1_000_000));
        assert_eq!(a.outcome, Outcome::Solved);
        assert_eq!(a.grid, b.grid);
        assert!(conflict(&a.grid).is_none() && !a.grid.contains(&0));
        for (g, s) in given.iter().zip(&a.grid) {
            assert!(*g == 0 || g == s);
        }
    }
}

#[test]
fn the_known_solution_of_the_easy_grid() {
    let solved = search(&grid(EASY), Order::FewestDigits, 0, 1000).grid;
    let known =
        "534678912 672195348 198342567 859761423 426853791 713924856 961537284 287419635 345286179";
    assert_eq!(solved, grid(known));
}

#[test]
fn the_cell_with_the_fewest_digits_saves_work() {
    let [few, rows] = ORDERS.map(|order| search(&grid(HARD), order, 0, 1_000_000).placed);
    assert!(few * 3 < rows, "{few} against {rows}");
}

#[test]
fn the_steps_replay_to_the_solution() {
    for order in ORDERS {
        let given = grid(EASY);
        let found = search(&given, order, usize::MAX, 1_000_000);
        let mut replay = given;
        for step in &found.steps {
            let cell = usize::from(step.cell);
            match step.event {
                Event::Place => {
                    assert_eq!(replay[cell], 0);
                    assert!(possible_digits(&replay, cell) & 1 << step.digit != 0);
                    replay[cell] = step.digit;
                }
                Event::TakeBack => {
                    assert_eq!(replay[cell], step.digit);
                    replay[cell] = 0;
                }
                Event::DeadEnd => assert_eq!(possible_digits(&replay, cell), 0),
            }
            assert_eq!(usize::from(step.depth), filled(&replay) - filled(&given));
        }
        assert_eq!(replay, found.grid);
        assert_eq!(found.placed - found.taken_back, 81 - filled(&given));
    }
}

#[test]
fn grids_without_a_solution_are_noticed() {
    // Two equal digits in a row.
    let mut twice = [0; 81];
    (twice[0], twice[5]) = (7, 7);
    assert_eq!(conflict(&twice), Some(0));
    let found = search(&twice, Order::RowByRow, 9, 9);
    assert_eq!(found.outcome, Outcome::Impossible);
    // No digit repeats, but the last cell of the first row has none left.
    let mut blocked = [0; 81];
    for (cell, digit) in (1..9).enumerate() {
        blocked[cell] = digit;
    }
    blocked[17] = 9;
    assert_eq!(conflict(&blocked), None);
    let found = search(&blocked, Order::FewestDigits, 9, 9);
    assert_eq!((found.outcome, found.placed), (Outcome::Impossible, 0));
    assert_eq!(found.steps[0].event, Event::DeadEnd);
}

#[test]
fn a_search_stops_at_its_limit() {
    let found = search(&grid(HARD), Order::RowByRow, 5, 50);
    assert_eq!(found.outcome, Outcome::GaveUp);
    assert_eq!((found.placed, found.steps.len()), (50, 5));
    assert_eq!(found.grid, grid(HARD));
}

#[test]
fn text_that_is_no_grid_is_an_error() {
    assert!(parse("123").is_err());
    assert!(parse(&"x".repeat(81)).is_err());
    assert!(parse(&"1".repeat(82)).is_err());
}
