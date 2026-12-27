use algorithms::graphs::any_angle::{Method, Walls};
use algorithms::graphs::informed_trees::{Obstacle, Point, Rule, Tree};

const PLAIN: Rule = Rule {
    reach: 2.0,
    improve: true,
    informed: false,
    pull: false,
};
const INFORMED: Rule = Rule {
    informed: true,
    ..PLAIN
};
const PULLED: Rule = Rule {
    pull: true,
    ..INFORMED
};

const START: Point = [2.0, 5.0];
const GOAL: Point = [18.0, 5.0];

/// Two walls with gaps on different sides.
fn blocks() -> Vec<Obstacle> {
    let block = |min, max| Obstacle::Block { min, max };
    vec![
        block([6.0, 0.0], [8.0, 7.0]),
        block([12.0, 3.0], [14.0, 10.0]),
    ]
}

fn best() -> f64 {
    let mut walls = Walls::new(20, vec![false; 200]);
    for y in 0..10 {
        for x in 0..2 {
            walls.set(6 + x, y, y < 7);
            walls.set(12 + x, y, y >= 3);
        }
    }
    walls.search([2, 5], [18, 5], Method::Zeta).length
}

fn grown(rule: Rule, seed: u64, tries: usize) -> Tree {
    let mut tree = Tree::new([20.0, 10.0], blocks(), START, GOAL, rule, seed);
    tree.grow(tries);
    tree
}

fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[test]
fn the_way_is_free_and_as_long_as_it_says() {
    for rule in [
        PLAIN,
        INFORMED,
        PULLED,
        Rule {
            improve: false,
            ..PLAIN
        },
    ] {
        for seed in 0..6 {
            let tree = grown(rule, seed, 1500);
            let way = tree.way();
            assert_eq!((way[0], way[way.len() - 1]), (START, GOAL));
            let length: f64 = way.windows(2).map(|w| distance(w[0], w[1])).sum();
            assert!((length - tree.length()).abs() < 1e-9);
            assert!(length >= best() - 1e-9, "{length} is too short");
            for (point, parent) in tree.points().iter().zip(tree.parents()) {
                if let Some(parent) = *parent {
                    let hit = blocks()
                        .iter()
                        .any(|b| b.hits(*point, tree.points()[parent]));
                    assert!(!hit);
                }
            }
        }
    }
}

/// How much too long the way is on average, in a room with this much space around the walls.
fn excess(rule: Rule, space: f64, tries: usize) -> f64 {
    let shift = |[x, y]: Point| [x + space, y + space];
    let walls: Vec<_> = blocks()
        .into_iter()
        .map(|block| match block {
            Obstacle::Block { min, max } => Obstacle::Block {
                min: shift(min),
                max: shift(max),
            },
            disc @ Obstacle::Disc { .. } => disc,
        })
        .chain(
            [[0.0, 20.0, -9.0, 0.0], [0.0, 20.0, 10.0, 19.0]].map(|[a, b, c, d]| {
                // A floor and a ceiling, so that the way stays the same.
                Obstacle::Block {
                    min: shift([a, c.max(-space)]),
                    max: shift([b, d.min(10.0 + space)]),
                }
            }),
        )
        .collect();
    let size = [20.0 + 2.0 * space, 10.0 + 2.0 * space];
    let one = |seed| {
        let mut tree = Tree::new(size, walls.clone(), shift(START), shift(GOAL), rule, seed);
        tree.grow(tries);
        tree.length() / best() - 1.0
    };
    (0..12).map(one).sum::<f64>() / 12.0
}

#[test]
fn each_trick_makes_the_way_shorter() {
    let [random, plain, informed, pulled] = [
        Rule {
            improve: false,
            ..PLAIN
        },
        PLAIN,
        INFORMED,
        PULLED,
    ]
    .map(|rule| excess(rule, 5.0, 1000));
    println!("too long by {random:.4}, {plain:.4}, {informed:.4}, {pulled:.4}");
    assert!(plain < 0.4 * random && informed < 0.7 * plain && pulled < 0.7 * informed);
}

#[test]
fn no_point_outside_of_the_ellipse_is_kept() {
    let mut tree = grown(INFORMED, 3, 600);
    let (before, length) = (tree.points().len(), tree.length());
    assert!(length.is_finite());
    tree.grow(600);
    assert!(tree.points().len() > before);
    for &point in &tree.points()[before..] {
        assert!(distance(START, point) + distance(point, GOAL) <= length);
    }
}

#[test]
fn without_a_way_there_is_no_ellipse() {
    let wall = Obstacle::Block {
        min: [9.0, 0.0],
        max: [11.0, 10.0],
    };
    let mut tree = Tree::new([20.0, 10.0], vec![wall], START, GOAL, PULLED, 1);
    tree.grow(500);
    assert!(tree.ellipse().is_none() && tree.way().is_empty());
    assert_eq!(tree.tries(), 500);
}

#[test]
fn a_disc_is_in_the_way_only_if_the_line_goes_through_it() {
    let disc = Obstacle::Disc {
        center: [0.0, 0.0],
        radius: 1.0,
    };
    assert!(disc.hits([-2.0, 0.5], [2.0, 0.5]));
    assert!(!disc.hits([-2.0, 1.0], [2.0, 1.0]));
    // The line would hit it, but it ends before.
    assert!(!disc.hits([-3.0, 0.0], [-2.0, 0.0]));
}
