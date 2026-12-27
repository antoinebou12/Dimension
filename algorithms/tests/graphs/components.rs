use algorithms::graphs::Graph;
use algorithms::graphs::components::{Step, order, plan, strong, strong_watched};
use algorithms::more_statistic::random::Pcg32;

fn random_graph(random: &mut Pcg32, places: usize, links: usize) -> Graph {
    let mut graph = Graph::new(places);
    for _ in 0..links {
        let [from, to] = [(); 2].map(|()| random.below(places as u32) as usize);
        graph.add(from, to, 1.0);
    }
    graph
}

/// Whether a way leads from each place to each other one.
fn reach(graph: &Graph) -> Vec<Vec<bool>> {
    let from = |start: usize| {
        let mut seen = vec![false; graph.len()];
        let mut open = vec![start];
        while let Some(at) = open.pop() {
            if !std::mem::replace(&mut seen[at], true) {
                open.extend(graph.links(at).iter().map(|link| link.to));
            }
        }
        seen
    };
    (0..graph.len()).map(from).collect()
}

#[test]
fn a_group_is_all_that_reaches_each_other() {
    let mut random = Pcg32::new(9);
    for round in 0..400 {
        let graph = random_graph(&mut random, 12, 6 + round % 20);
        let (groups, reach) = (strong(&graph), reach(&graph));
        for a in 0..12 {
            for b in 0..12 {
                assert_eq!(groups[a] == groups[b], reach[a][b] && reach[b][a]);
                assert!(!reach[a][b] || groups[b] <= groups[a]);
            }
        }
        let (mut entered, mut grouped) = (0, 0);
        strong_watched(&graph, |step| match step {
            Step::Enter { .. } => entered += 1,
            Step::Group(members) => grouped += members.len(),
            Step::Known { .. } => {}
        });
        assert_eq!((entered, grouped), (12, 12));
    }
}

#[test]
fn an_order_exists_unless_there_is_a_circle() {
    let mut random = Pcg32::new(10);
    let mut circles = 0;
    for round in 0..400 {
        let graph = random_graph(&mut random, 10, 4 + round % 10);
        match order(&graph) {
            Ok(order) => {
                let mut position = [usize::MAX; 10];
                for (i, &place) in order.iter().enumerate() {
                    position[place] = i;
                }
                for from in 0..10 {
                    assert!(position[from] < 10);
                    let links = graph.links(from).iter();
                    assert!(
                        links
                            .into_iter()
                            .all(|link| position[from] < position[link.to])
                    );
                }
            }
            Err(circle) => {
                circles += 1;
                for (i, &from) in circle.iter().enumerate() {
                    let to = circle[(i + 1) % circle.len()];
                    assert!(
                        graph.links(from).iter().any(|link| link.to == to),
                        "{circle:?}"
                    );
                }
            }
        }
    }
    assert!((50..350).contains(&circles), "{circles}");
}

#[test]
fn a_critical_task_delays_everything() {
    let mut random = Pcg32::new(13);
    for _ in 0..100 {
        let mut tasks = Graph::new(9);
        for _ in 0..12 {
            let [a, b] = [(); 2].map(|()| random.below(9) as usize);
            if a != b {
                tasks.add(a.min(b), a.max(b), f64::from(random.below(2)));
            }
        }
        let durations: Vec<f64> = (0..9).map(|_| f64::from(1 + random.below(9))).collect();
        let before = plan(&tasks, &durations).unwrap();
        assert!(before.slack.contains(&0.0));
        for task in 0..9 {
            for late in [before.slack[task], before.slack[task] + 1.0] {
                let mut longer = durations.clone();
                longer[task] += late;
                let delay = plan(&tasks, &longer).unwrap().end - before.end;
                assert_eq!(delay, late - before.slack[task]);
            }
        }
    }
}
