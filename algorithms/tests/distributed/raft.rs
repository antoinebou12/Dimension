use algorithms::distributed::raft::*;
use algorithms::more_statistic::Pcg32;
use std::collections::HashMap;

/// The safety rules of the paper (figure 3), tested after every step.
#[derive(Default)]
struct Rules {
    leaders: HashMap<u64, usize>,
    committed: Vec<Entry>,
}

impl Rules {
    fn check(&mut self, cluster: &Cluster) {
        for (id, node) in cluster.nodes().iter().enumerate() {
            // Election safety: at most one leader in each term.
            if node.role() == Role::Leader {
                let leader = *self.leaders.entry(node.term()).or_insert(id);
                assert_eq!(leader, id, "two leaders in term {}", node.term());
            }
            // State machine safety: what is committed once is the same everywhere and forever.
            let known = node.committed();
            let shared = known.len().min(self.committed.len());
            assert_eq!(known[..shared], self.committed[..shared]);
            self.committed.extend(&known[shared..]);
        }
    }

    /// Log matching: if two logs have an entry with the same place and term, everything before it
    /// is the same too.
    fn check_logs(cluster: &Cluster) {
        for a in cluster.nodes() {
            for b in cluster.nodes() {
                let pairs = a.log().iter().zip(b.log());
                let last = pairs.clone().rposition(|(x, y)| x.term == y.term);
                let same = last.map_or(0, |i| i + 1);
                assert_eq!(a.log()[..same], b.log()[..same]);
            }
        }
    }
}

#[test]
fn nothing_breaks_the_rules_under_random_failures() {
    let mut committed = 0;
    let mut elections = 0;
    for seed in 0..200 {
        let mut random = Pcg32::new(seed);
        let count = [3, 4, 5, 7][random.below(4) as usize];
        let mut cluster = Cluster::new(count, seed);
        let mut rules = Rules::default();
        let mut value = 0;
        cluster.delay = 1 + random.below(40);
        cluster.loss = 0.3 * random.unit();
        for _ in 0..5000 {
            // Something fails about every 80 ms, and the leader most of all.
            let id = random.below(count as u32) as usize;
            match random.below(400) {
                0 => cluster.set_running(id, false),
                1 | 2 => cluster.set_running(cluster.leader().unwrap_or(id), false),
                3..11 => cluster.set_running(id, true),
                11 => {
                    let side: Vec<_> = (0..count).map(|_| random.below(2)).collect();
                    cluster.split(&side);
                }
                12..15 => cluster.split(&vec![0; count]),
                15..30 => {
                    value += 1;
                    cluster.propose(value);
                }
                _ => {}
            }
            cluster.step();
            rules.check(&cluster);
        }
        Rules::check_logs(&cluster);
        committed += rules.committed.len();
        elections += rules.leaders.len();
    }
    // The test would be worthless if nothing had happened.
    assert!(
        committed > 5000 && elections > 1000,
        "{committed} {elections}"
    );
}

#[test]
fn a_majority_makes_progress_and_catches_up() {
    for seed in 0..40 {
        let mut random = Pcg32::new(1000 + seed);
        let mut cluster = Cluster::new(5, seed);
        cluster.loss = 0.05;
        // Two of five are down, and the other three have to agree.
        let mut order = [0, 1, 2, 3, 4];
        random.shuffle(&mut order);
        cluster.set_running(order[0], false);
        cluster.set_running(order[1], false);
        for time in 0..4000 {
            if time % 100 == 99 {
                cluster.propose(time);
            }
            cluster.step();
        }
        let up = cluster.nodes()[order[2]].committed().len();
        assert!(up > 20, "seed {seed}: {up}");
        assert!(cluster.nodes()[order[0]].log().is_empty());

        cluster.set_running(order[0], true);
        cluster.set_running(order[1], true);
        cluster.propose(1);
        (0..3000).for_each(|_| cluster.step());
        cluster.propose(2);
        (0..1000).for_each(|_| cluster.step());
        let first = cluster.nodes()[0].committed();
        assert!(first.len() > up);
        assert!(cluster.nodes().iter().all(|n| n.committed() == first));
    }
}

#[test]
fn a_minority_never_commits() {
    let mut cluster = Cluster::new(5, 1);
    (0..1000).for_each(|_| cluster.step());
    let old = cluster.leader().unwrap();
    cluster.propose(7).unwrap();
    (0..200).for_each(|_| cluster.step());
    assert!(cluster.nodes().iter().all(|n| n.committed().len() == 1));

    // The leader stays with one other, and three are on the other side.
    let partner = (old + 1) % 5;
    let side = [0, 1, 2, 3, 4].map(|id| u32::from(id == old || id == partner));
    cluster.split(&side);
    cluster.propose(8);
    (0..2000).for_each(|_| cluster.step());
    assert_eq!(cluster.nodes()[old].role(), Role::Leader);
    assert_eq!(cluster.nodes()[old].log().len(), 2);
    assert_eq!(cluster.nodes()[old].committed().len(), 1);

    // The other side has its own leader with a higher term, and it can commit.
    let new = cluster.leader().unwrap();
    assert_ne!(new, old);
    cluster.propose(9).unwrap();
    (0..200).for_each(|_| cluster.step());
    let values = |cluster: &Cluster, id: usize| -> Vec<_> {
        let entries = cluster.nodes()[id].committed().iter();
        entries.map(|entry| entry.value).collect()
    };
    assert_eq!(values(&cluster, new), [7, 9]);

    // After the repair, the value 8 is gone, and all five have the same log.
    cluster.split(&[0; 5]);
    (0..2000).for_each(|_| cluster.step());
    for id in 0..5 {
        assert_eq!(values(&cluster, id), [7, 9]);
    }
}

#[test]
fn one_computer_alone_agrees_with_itself() {
    let mut cluster = Cluster::new(1, 1);
    (0..400).for_each(|_| cluster.step());
    assert_eq!(cluster.propose(5), Some(0));
    assert_eq!(cluster.nodes()[0].committed().len(), 1);
}

fn append(from: usize, term: u64, entries: &[Entry]) -> Message {
    let body = Body::Append {
        previous_index: 0,
        previous_term: 0,
        entries: entries.to_vec(),
        commit: 0,
    };
    Message {
        from,
        to: 0,
        term,
        body,
    }
}

#[test]
fn an_old_message_does_not_cut_the_log() {
    let mut node = Node::new(0, 3, 1);
    let entries = [1, 2, 3].map(|value| Entry { term: 1, value });
    node.receive(append(1, 1, &entries));
    node.receive(append(1, 1, &entries[..1]));
    assert_eq!(node.log(), entries);
    // Entries of another term do replace the end.
    let new = Entry { term: 2, value: 9 };
    node.receive(append(2, 2, &[entries[0], new]));
    assert_eq!(node.log(), [entries[0], new]);
}

#[test]
fn a_leader_does_not_count_copies_of_an_older_term() {
    // Figure 8 of the paper: another computer could still win and replace the old entry.
    let mut node = Node::new(0, 3, 1);
    let old = Entry { term: 2, value: 5 };
    node.receive(append(1, 2, &[old]));
    while node.role() != Role::Candidate {
        node.tick();
    }
    let answer = |term, body| Message {
        from: 2,
        to: 0,
        term,
        body,
    };
    node.receive(answer(3, Body::Vote { granted: true }));
    assert_eq!((node.role(), node.term()), (Role::Leader, 3));
    let has = |last_index| Body::Appended {
        success: true,
        last_index,
    };
    node.receive(answer(3, has(1)));
    assert_eq!(node.committed(), []);
    // A new entry commits both.
    node.propose(6).unwrap();
    node.receive(answer(3, has(2)));
    assert_eq!(node.committed(), [old, Entry { term: 3, value: 6 }]);
}
