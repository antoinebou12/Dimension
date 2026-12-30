use algorithms::learning::grid_world::{ACTIONS, Cell, GridWorld, WorldError};
use algorithms::learning::q_learning::{
    Agent, Rule, Settings, best_value, best_way, value_iteration,
};
use algorithms::statistic::Pcg32;
use std::collections::VecDeque;

/// Steps from each cell to the nearest goal, by a search that knows the map.
fn steps_to_goal(world: &GridWorld) -> Vec<Option<i32>> {
    let mut steps = vec![None; world.cells.len()];
    let mut queue = VecDeque::new();
    let free = || (0..world.cells.len()).filter(|&cell| world.is_free(cell));
    let next_of = |cell: usize| (0..ACTIONS).map(move |a| world.outcomes(cell, a)[0]);
    for cell in free() {
        if next_of(cell).any(|o| o.next.is_none() && o.reward > 0.0) {
            steps[cell] = Some(1);
            queue.push_back(cell);
        }
    }
    while let Some(now) = queue.pop_front() {
        for cell in free() {
            if steps[cell].is_none() && next_of(cell).any(|o| o.next == Some(now)) {
                steps[cell] = steps[now].map(|n: i32| n + 1);
                queue.push_back(cell);
            }
        }
    }
    steps
}

fn random_world(random: &mut Pcg32) -> GridWorld {
    let mut world = GridWorld::parse("......G\n.......\n.......\n.......\nS......").unwrap();
    for cell in 0..world.cells.len() {
        if cell != world.start && world.is_free(cell) {
            world.cells[cell] = match random.below(10) {
                0 | 1 => Cell::Wall,
                2 => Cell::End(-1.0),
                _ => Cell::Free,
            };
        }
    }
    world
}

#[test]
fn value_iteration_finds_the_table_of_russell_and_norvig() {
    // Figure 17.3 of the book: a step costs 0.04, and the agent slips in one of five steps.
    let mut world = GridWorld::parse("...G\n.#.x\nS...").unwrap();
    world.step_reward = -0.04;
    world.slip = 0.2;
    // The book gives the reward for being in a cell, so it pays for the first cell too.
    world.cells[3] = Cell::End(1.0);
    world.cells[7] = Cell::End(-1.0);
    let values = value_iteration(&world, 1.0, 1e-12, 10_000);
    let table = [
        (0, 0.812),
        (1, 0.868),
        (2, 0.918),
        (4, 0.762),
        (6, 0.660),
        (8, 0.705),
        (9, 0.655),
        (10, 0.611),
        (11, 0.388),
    ];
    for (cell, value) in table {
        let ours = best_value(&values, cell) - 0.04;
        assert!((ours - value).abs() < 6e-4, "cell {cell}: {ours}");
    }
}

#[test]
fn on_firm_ground_a_reward_shrinks_with_each_step() {
    let mut random = Pcg32::new(3);
    for _ in 0..50 {
        let world = random_world(&mut random);
        let steps = steps_to_goal(&world);
        let values = value_iteration(&world, 0.9, 1e-13, 1000);
        for cell in (0..world.cells.len()).filter(|&cell| world.is_free(cell)) {
            // Without a way to the goal, it is best to walk in circles for nothing. If all ways
            // lead into a pit, the walls still hold the agent.
            let exact = steps[cell].map_or(0.0, |n| 0.9_f64.powi(n - 1));
            assert!((best_value(&values, cell) - exact).abs() < 1e-9);
        }
    }
}

#[test]
fn q_learning_finds_the_exact_table_even_if_it_only_walks_at_random() {
    let mut random = Pcg32::new(5);
    let settings = Settings {
        rate: 1.0,
        discount: 0.9,
        random: 1.0,
    };
    for seed in 0..10 {
        let world = random_world(&mut random);
        let exact = value_iteration(&world, 0.9, 1e-13, 1000);
        let mut agent = Agent::new(&world, seed);
        for step in 0..200_000 {
            // Now and then it begins somewhere else, so that it gets behind walls and pits too.
            if step % 50 == 0 {
                agent.place = world.start;
                let place = random.below(world.cells.len() as u32) as usize;
                if world.is_free(place) {
                    agent.place = place;
                }
            }
            agent.step(&world, Rule::QLearning, settings);
        }
        for (ours, exact) in agent.values.iter().zip(&exact) {
            assert!((ours - exact).abs() < 1e-9, "{ours} {exact}");
        }
    }
}

#[test]
fn on_slippery_ground_smaller_and_smaller_steps_find_the_average() {
    let mut world = GridWorld::parse("...G\n.#.x\nS...").unwrap();
    world.slip = 0.2;
    let exact = value_iteration(&world, 0.9, 1e-13, 1000);
    let mut agent = Agent::new(&world, 1);
    let mut run = |steps: usize, rate: f64| {
        let settings = Settings {
            rate,
            discount: 0.9,
            random: 1.0,
        };
        for _ in 0..steps {
            agent.step(&world, Rule::QLearning, settings);
        }
        let differences = agent.values.iter().zip(&exact);
        differences.fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()))
    };
    // With a large rate, the last surprise counts too much, however long the agent walks.
    let large = run(100_000, 0.5);
    run(100_000, 0.05);
    run(100_000, 0.01);
    let small = run(400_000, 0.001);
    assert!(large > 0.2 && small < 0.04, "{large} {small}");
}

/// Mean reward per episode over many agents, without the first 200 episodes, and how many of them
/// have learned a way of the given length.
fn cliff(rule: Rule, random: f64, way: usize) -> (f64, usize) {
    let world = GridWorld::cliff();
    let settings = Settings {
        rate: 0.5,
        discount: 1.0,
        random,
    };
    let mut sum = 0.0;
    let mut same = 0;
    for seed in 0..50 {
        let mut agent = Agent::new(&world, seed);
        for episode in 0..500 {
            let (reward, _) = agent.episode(&world, rule, settings, 10_000);
            if episode >= 200 {
                sum += reward / (50.0 * 300.0);
            }
        }
        let (cells, arrives) = best_way(&world, &agent.values);
        same += usize::from(arrives && cells.len() == way);
    }
    (sum, same)
}

#[test]
fn at_the_cliff_sarsa_earns_more_but_q_learning_knows_the_shortest_way() {
    // Example 6.6 of Sutton and Barto: about 25 lost per episode for Sarsa and 50 for Q-learning.
    let (q, shortest) = cliff(Rule::QLearning, 0.1, 13);
    let (sarsa, short) = cliff(Rule::Sarsa, 0.1, 13);
    assert!((-60.0..-40.0).contains(&q), "{q}");
    assert!((-32.0..-20.0).contains(&sarsa), "{sarsa}");
    assert_eq!(shortest, 50);
    assert_eq!(short, 0);
}

#[test]
fn the_exact_values_at_the_cliff_count_the_steps() {
    let world = GridWorld::cliff();
    let values = value_iteration(&world, 1.0, 1e-12, 1000);
    // Up, eleven times right and down.
    assert_eq!(best_value(&values, world.start), -13.0);
    let (way, arrives) = best_way(&world, &values);
    assert!(arrives);
    assert_eq!(way.len(), 13);
    // From the start, a step to the right falls and has to start again.
    assert_eq!(values[world.start * ACTIONS + 1], -113.0);
}

#[test]
fn an_update_goes_a_part_of_the_way() {
    let world = GridWorld::parse("SG").unwrap();
    let mut agent = Agent::new(&world, 1);
    let settings = Settings {
        rate: 0.25,
        discount: 0.9,
        random: 0.0,
    };
    let mut value = 0.0;
    for _ in 0..100 {
        let update = agent.step(&world, Rule::QLearning, settings);
        assert_eq!(update.state, 0);
        if update.next.is_none() {
            assert_eq!((update.old, update.target), (value, 1.0));
            value += 0.25 * (1.0 - value);
            assert_eq!((update.new, agent.values[1]), (value, value));
        }
    }
    assert!(value > 0.99);
}

#[test]
fn an_update_takes_the_best_number_of_the_next_cell() {
    let world = GridWorld::parse("S.G").unwrap();
    let settings = Settings {
        rate: 0.5,
        discount: 0.9,
        random: 0.0,
    };
    let mut agent = Agent::new(&world, 2);
    // The first reward: half of the way from 0 to 1.
    let first = std::iter::repeat_with(|| agent.step(&world, Rule::QLearning, settings))
        .find(|update| update.next.is_none())
        .unwrap();
    assert_eq!((first.state, first.action), (1, 1));
    assert_eq!((first.old, first.target, first.new), (0.0, 1.0, 0.5));
    // One step earlier, the target is 0 + 0.9 · 0.5, and half of it is 0.225.
    let second = std::iter::repeat_with(|| agent.step(&world, Rule::QLearning, settings))
        .find(|update| update.new != 0.0)
        .unwrap();
    assert_eq!((second.state, second.action), (0, 1));
    assert_eq!((second.next, second.ahead), (Some(1), Some(1)));
    assert!((second.target - 0.45).abs() < 1e-15);
    assert!((second.new - 0.225).abs() < 1e-15);
}

#[test]
fn the_news_travels_back_one_cell_per_episode() {
    let world = GridWorld::parse("S......G").unwrap();
    let settings = Settings {
        rate: 0.5,
        discount: 0.9,
        random: 0.0,
    };
    for seed in 0..50 {
        let mut agent = Agent::new(&world, seed);
        for episode in 1..=7 {
            agent.episode(&world, Rule::QLearning, settings, 100_000);
            let known: Vec<_> = (0..7)
                .map(|cell| best_value(&agent.values, cell) > 0.0)
                .collect();
            let expected: Vec<_> = (0..7).map(|cell| cell + episode >= 7).collect();
            assert_eq!(known, expected, "seed {seed}, episode {episode}");
        }
        // Now it knows the whole way, so it needs no more than seven steps.
        let (reward, steps) = agent.episode(&world, Rule::QLearning, settings, 100);
        assert_eq!((reward, steps), (1.0, 7));
    }
}

#[test]
fn an_agent_that_never_tries_anything_stays_with_the_first_prize() {
    let world = GridWorld::parse("........\n........\ng..S...G").unwrap();
    let ends = |random: f64, episodes: usize| -> Vec<bool> {
        let settings = |random| Settings {
            rate: 0.5,
            discount: 0.9,
            random,
        };
        (1..=100)
            .map(|seed| {
                let mut agent = Agent::new(&world, seed);
                for _ in 0..episodes {
                    agent.episode(&world, Rule::QLearning, settings(random), 10_000);
                }
                agent
                    .episode(&world, Rule::QLearning, settings(0.0), 10_000)
                    .0
                    == 1.0
            })
            .collect()
    };
    let count = |large: &[bool]| large.iter().filter(|&&large| large).count();
    let few = ends(0.0, 200);
    assert!((5..40).contains(&count(&few)), "{}", count(&few));
    // Ten times as much practice changes nothing.
    assert_eq!(few, ends(0.0, 2000));
    assert!(count(&ends(0.3, 1000)) > 65);
    assert_eq!(count(&ends(1.0, 1000)), 100);
}

#[test]
fn the_discount_decides_between_a_near_and_a_large_prize() {
    // Two steps to 0.3, or seven steps to 1. Both are equal at 0.3 · γ = γ⁶.
    let world = GridWorld::parse("g.S......G").unwrap();
    let limit = 0.3_f64.powf(0.2);
    for (discount, first) in [(limit - 0.01, 1), (limit + 0.01, 3)] {
        let exact = value_iteration(&world, discount, 1e-14, 1000);
        let (way, arrives) = best_way(&world, &exact);
        assert!(arrives);
        assert_eq!(way[1], first, "{discount}");
        let worth = (0.3 * discount).max(discount.powi(6));
        assert!((best_value(&exact, world.start) - worth).abs() < 1e-12);
    }
}

#[test]
fn an_agent_that_knows_nothing_has_no_way() {
    let world = GridWorld::parse("SG").unwrap();
    assert_eq!(best_way(&world, &[0.0; 8]), (vec![0], false));
    assert_eq!(
        best_way(&world, &[0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
        (vec![0], true)
    );
}

#[test]
fn pictures_that_are_no_worlds() {
    assert_eq!(GridWorld::parse(""), Err(WorldError::Size));
    assert_eq!(GridWorld::parse("S.\n."), Err(WorldError::Size));
    assert_eq!(GridWorld::parse(".."), Err(WorldError::Start));
    assert_eq!(GridWorld::parse("SS"), Err(WorldError::Start));
    assert_eq!(GridWorld::parse("S?"), Err(WorldError::Letter('?')));
    // A start without a way out is a world, only not an interesting one.
    let world = GridWorld::parse("S#").unwrap();
    let mut agent = Agent::new(&world, 1);
    let settings = Settings {
        rate: 1.0,
        discount: 1.0,
        random: 0.5,
    };
    assert_eq!(agent.episode(&world, Rule::Sarsa, settings, 50), (0.0, 50));
}
