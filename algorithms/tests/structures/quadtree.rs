use algorithms::statistic::Pcg32;
use algorithms::structures::quadtree::*;

/// A box around a random place, also a little outside of the square from 0 to 100.
fn random_rect(random: &mut Pcg32, size: f32) -> Rect {
    let [x, y] = [0; 2].map(|_| random.unit_f32() * 104.0 - 2.0);
    let [w, h] = [0; 2].map(|_| random.unit_f32() * size);
    [x, y, x + w, y + h]
}

fn check(tree: &Quadtree, rects: &[Option<Rect>], random: &mut Pcg32) {
    let there = |i: &usize| rects[*i].is_some();
    assert_eq!(tree.len(), (0..rects.len()).filter(there).count());
    let mut stored = 0;
    for cell in tree.cells() {
        stored += cell.own;
        assert!(cell.total >= cell.own);
    }
    assert_eq!(stored, tree.len());

    for _ in 0..20 {
        let wanted = random_rect(random, 40.0);
        let mut found = tree.query(&wanted);
        found.sort_unstable();
        let all = (0..rects.len()).filter(|&i| rects[i].is_some_and(|r| overlap(&r, &wanted)));
        assert_eq!(found, all.collect::<Vec<_>>());

        let point = [wanted[0], wanted[1]];
        let far = |r: Rect| {
            let x = (r[0] - point[0]).max(point[0] - r[2]).max(0.0);
            let y = (r[1] - point[1]).max(point[1] - r[3]).max(0.0);
            x.hypot(y)
        };
        let best = rects.iter().flatten().map(|r| far(*r));
        let nearest = tree.nearest(point).map(|i| far(tree.rect(i).unwrap()));
        assert_eq!(nearest, best.min_by(f32::total_cmp));
    }

    let mut pairs = Vec::new();
    tree.pairs(|a, b| pairs.push((a, b)));
    pairs.sort_unstable();
    let mut all = Vec::new();
    for a in 0..rects.len() {
        for b in a + 1..rects.len() {
            if let (Some(p), Some(q)) = (rects[a], rects[b])
                && overlap(&p, &q)
            {
                all.push((a, b));
            }
        }
    }
    assert_eq!(pairs, all);
}

#[test]
fn it_finds_the_same_as_testing_everything_while_things_come_move_and_go() {
    let mut random = Pcg32::new(7);
    for (capacity, deepest, loose) in [(1, 6, 1.0), (4, 8, 2.0), (8, 10, 1.3)] {
        for size in [0.0, 3.0, 30.0] {
            let mut tree = Quadtree::with([0.0, 0.0], 100.0, capacity, deepest, loose);
            let mut rects: Vec<Option<Rect>> = Vec::new();
            check(&tree, &rects, &mut random);
            for round in 0..6 {
                for _ in 0..60 {
                    let rect = random_rect(&mut random, size);
                    let number = tree.insert(rect);
                    rects.resize(rects.len().max(number + 1), None);
                    assert!(rects[number].replace(rect).is_none());
                }
                for (i, slot) in rects.iter_mut().enumerate() {
                    let Some(rect) = slot else { continue };
                    if random.below(3) == 0 {
                        assert!(tree.remove(i));
                        *slot = None;
                    } else {
                        // Small steps, and a jump now and then.
                        let by = if random.below(9) == 0 { 60.0 } else { 2.0 };
                        let [x, y] = [0; 2].map(|_| by * (random.unit_f32() - 0.5));
                        *rect = [rect[0] + x, rect[1] + y, rect[2] + x, rect[3] + y];
                        tree.update(i, *rect);
                    }
                }
                assert!(!tree.remove(rects.len() + round));
                check(&tree, &rects, &mut random);
            }
            for i in 0..rects.len() {
                tree.remove(i);
            }
            assert!(tree.is_empty());
            assert_eq!(tree.cells().len(), 1, "empty cells become one again");
        }
    }
}

#[test]
fn it_needs_far_fewer_tests_than_pairs() {
    let mut random = Pcg32::new(3);
    let tests = |loose: f32, random: &mut Pcg32| {
        let mut tree = Quadtree::with([0.0, 0.0], 100.0, 8, 10, loose);
        for _ in 0..4000 {
            let [x, y] = [0; 2].map(|_| random.unit_f32() * 99.0);
            tree.insert([x, y, x + 0.6, y + 0.6]);
        }
        tree.pairs(|_, _| {})
    };
    let plain = tests(1.0, &mut random);
    let loose = tests(2.0, &mut random);
    // All pairs would be eight million tests.
    assert!(plain < 1_200_000, "{plain}");
    // Without loose cells, everybody tests the boxes that lie on the lines.
    assert!(loose < plain / 3, "{loose} against {plain}");
}

#[test]
fn it_stays_as_good_while_everything_moves() {
    let mut random = Pcg32::new(5);
    let mut places: Vec<[f32; 2]> = (0..2000)
        .map(|_| [0; 2].map(|_| random.unit_f32() * 99.0))
        .collect();
    let rect = |[x, y]: [f32; 2]| [x, y, x + 0.8, y + 0.8];
    let build = |places: &[[f32; 2]]| {
        let mut tree = Quadtree::with([0.0, 0.0], 100.0, 8, 9, 2.0);
        for place in places {
            tree.insert(rect(*place));
        }
        tree
    };
    let mut moved = build(&places);
    for _ in 0..200 {
        for (i, place) in places.iter_mut().enumerate() {
            *place = place.map(|x| (x + random.unit_f32() - 0.5).clamp(0.0, 99.0));
            moved.update(i, rect(*place));
        }
    }
    let [moved, fresh] = [moved, build(&places)].map(|tree| tree.pairs(|_, _| {}));
    assert!(moved < 3 * fresh / 2, "{moved} against {fresh}");
}

#[test]
fn a_thousand_things_in_one_place_do_not_split_forever() {
    let mut tree = Quadtree::with([0.0, 0.0], 1.0, 4, 7, 1.0);
    for _ in 0..1000 {
        tree.insert_point([0.3, 0.3]);
    }
    assert_eq!(tree.cells().iter().map(|c| c.depth).max(), Some(7));
    assert_eq!(tree.query(&[0.3, 0.3, 0.3, 0.3]).len(), 1000);
    assert!(tree.query(&[0.31, 0.0, 1.0, 1.0]).is_empty());
}
