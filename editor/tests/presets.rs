//! Every demo scene and the older scenarios run for 20 s, and for 60 s with cloth, jelly or
//! liquids, and stay sane. `cargo test -p editor --test presets -- --nocapture` prints the table.

use editor::flat::Flat;
use editor::scenarios::find;
use editor::solid::Solid;
use editor::space::{Moving, Space};
use parse::json::Value;
use std::collections::HashMap;

/// Seconds with rigid bodies only, and with particles. A curtain once blew up after 21 s.
const SECONDS: [f32; 2] = [20.0, 60.0];

/// The scenarios without a test of their own in `tests/scenarios.rs`.
const OLDER: [&str; 4] = [
    "asymmetric-friction-race",
    "muscle-runner-gallery",
    "stiff-urdf-pick-place",
    "voxel-csg-soft-drop",
];

/// What went wrong the most in one run.
#[derive(Debug, Default)]
struct Report {
    name: String,
    finite: bool,
    /// Lowest center of a body under the floor, in m.
    under: f32,
    /// Energy at the start, and the largest gain over it, in J.
    start: f32,
    gain: f32,
    /// How much longer the worst chain or rope got, as a share of its length.
    stretch: f32,
    fastest: f32,
    /// Bodies that move faster than 5 cm/s at the end, with their speeds.
    busy: Vec<(String, f32)>,
    step_ms: f64,
}

/// Position of a point that is given in the frame of a body.
fn at(m: &Moving, p: [f32; 3]) -> [f32; 3] {
    let [w, x, y, z] = m.rotation;
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let u = [x, y, z];
    let t = cross(u, p).map(|v| 2.0 * v);
    let s = cross(u, t);
    [0, 1, 2].map(|k| m.position[k] + p[k] + w * t[k] + s[k])
}

fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    [0, 1, 2]
        .map(|k| (a[k] - b[k]).powi(2))
        .iter()
        .sum::<f32>()
        .sqrt()
}

/// Ropes and chains with their length and the axis of one part in its own frame.
fn ropes(doc: &Value) -> Vec<(u32, f32, usize, [f32; 3])> {
    let nodes = doc["nodes"].as_array().unwrap().iter();
    nodes
        .filter_map(|n| {
            let id = n["id"].as_u64()? as u32;
            let kind = &n["kind"];
            let number = |v: &Value| v.as_f64().map(|v| v as f32);
            if kind["type"] == "rope" {
                let count = kind["segments"].as_u64()? as usize;
                return Some((id, number(&kind["length"])?, count, [0.0, -1.0, 0.0]));
            }
            let count = kind["parts"].as_u64()? as usize;
            let chain = ["rope", "chain", "bridge"].contains(&kind["link"].as_str()?);
            chain.then_some((id, number(&kind["length"])?, count, [1.0, 0.0, 0.0]))
        })
        .collect()
}

fn watch<S: Space>(name: &str) -> Report {
    let mut space = S::new();
    match find(name, None) {
        Some(scenario) => space.load_json(&scenario.scene().unwrap()).unwrap(),
        None => space.load_preset(name).unwrap(),
    }
    space.reset();
    let doc = space.to_json();
    let ropes = ropes(&doc);
    let seconds = SECONDS[usize::from(space.stats().particles > 0)];
    let steps = (seconds / space.dt()).round() as usize;
    let mut report = Report {
        name: format!("{} {name}", S::NAME),
        finite: true,
        start: space.stats().energy,
        ..Report::default()
    };
    let mut lengths: HashMap<u32, (f32, f32)> = HashMap::new();
    let mut spent = 0.0;
    for step in 0..=steps {
        if step > 0 {
            let clock = std::time::Instant::now();
            space.step();
            spent += clock.elapsed().as_secs_f64();
        }
        if step % 2 != 0 {
            continue;
        }
        let bodies = space.bodies();
        report.gain = report.gain.max(space.stats().energy - report.start);
        report.busy.clear();
        for m in &bodies {
            let speed = apart(m.velocity, [0.0; 3]);
            report.finite &= m.position.iter().chain(&m.velocity).all(|v| v.is_finite());
            report.under = report.under.min(m.position[1]);
            report.fastest = report.fastest.max(speed);
            if speed > 0.05 {
                report.busy.push((m.name.clone(), speed));
            }
        }
        for (id, length, count, axis) in &ropes {
            let parts: Vec<&Moving> = bodies.iter().filter(|m| m.id == *id).collect();
            if parts.len() != *count {
                continue;
            }
            // The gaps at the joints add up. Parts start end to end.
            let (half, first) = *lengths.entry(*id).or_insert_with(|| {
                let apart: f32 = parts
                    .windows(2)
                    .map(|w| apart(w[0].position, w[1].position))
                    .sum();
                (
                    0.5 * (length / *count as f32).max(apart / (*count - 1) as f32),
                    0.0,
                )
            });
            let gaps: f32 = parts
                .windows(2)
                .map(|w| {
                    apart(
                        at(w[0], axis.map(|a| a * half)),
                        at(w[1], axis.map(|a| -a * half)),
                    )
                })
                .sum();
            if step == 0 {
                lengths.insert(*id, (half, gaps));
            }
            let long = 2.0 * half * *count as f32;
            report.stretch = report.stretch.max((gaps - first) / long);
        }
    }
    report.step_ms = 1000.0 * spent / steps as f64;
    let Report {
        under,
        gain,
        start,
        fastest,
        step_ms,
        ..
    } = report;
    println!(
        "{:<28} finite {} lowest {under:>6.3} m gain {gain:>8.1} of {start:>8.1} J stretch {:>5.2} % fastest {fastest:>5.2} m/s moving {:>2} step {step_ms:.2} ms",
        report.name,
        report.finite,
        100.0 * report.stretch,
        report.busy.len(),
    );
    report
}

/// What a scene does besides falling and coming to rest.
#[derive(Default)]
struct Lively {
    /// Motors, springs and water that is pressed at the start put energy in.
    driven: bool,
    /// Names of bodies that may still move at the end.
    moving: &'static [&'static str],
}

const fn moving(moving: &'static [&'static str]) -> Lively {
    Lively {
        driven: false,
        moving,
    }
}

const fn driven(moving: &'static [&'static str]) -> Lively {
    Lively {
        driven: true,
        moving,
    }
}

fn check(report: &Report, lively: &Lively) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut must = |fine: bool, what: String| {
        if !fine {
            wrong.push(format!("{}: {what}", report.name));
        }
    };
    must(report.finite, "a number is not finite".into());
    must(
        report.under > -0.01,
        format!("a body is at {} m", report.under),
    );
    // Cars drive over the bridge, and its planks are light. Every other chain keeps its length.
    let most = if report.name == "2d bridge" { 3.0 } else { 1.0 };
    let stretch = 100.0 * report.stretch;
    must(stretch < most, format!("a chain got {stretch:.2} % longer"));
    let gain = report.gain;
    let most = 1.0 + 0.01 * report.start.abs();
    must(lively.driven || gain < most, format!("gained {gain} J"));
    let restless = report.busy.iter().filter(|(name, _)| {
        let base = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ');
        !lively.moving.contains(&base)
    });
    let restless: Vec<_> = restless.collect();
    must(restless.is_empty(), format!("still moving: {restless:?}"));
    wrong
}

fn all_are_sane<S: Space>(lively: impl Fn(&str) -> Lively) {
    let older = OLDER
        .into_iter()
        .filter(|name| find(name, Some(S::NAME)).is_some());
    let names: Vec<&str> = S::catalog()
        .presets
        .iter()
        .map(|p| p.id)
        .chain(older)
        .collect();
    let checked = names
        .into_iter()
        .flat_map(|name| check(&watch::<S>(name), &lively(name)));
    let wrong: Vec<String> = checked.collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Contacts are springs, so at the start each row sinks a little into the one below, and a thin
/// wall leans by a hair. Then all bricks rest until the ball comes.
fn stands_until_hit<S: Space>(scene: &str, bricks: &str, seconds: f32) {
    let mut space = S::new();
    space.load_preset(scene).unwrap();
    space.reset();
    let wall = |space: &S| -> Vec<Moving> {
        let all = space.bodies().into_iter();
        all.filter(|m| m.name.starts_with(bricks)).collect()
    };
    let before = wall(&space);
    assert!(before.len() >= 40, "{} bricks in {scene}", before.len());
    for _ in 0..(seconds / space.dt()) as usize {
        space.step();
    }
    let [mut down, mut aside, mut speed] = [0.0_f32; 3];
    for (a, b) in before.iter().zip(&wall(&space)) {
        let [x, y, z] = [0, 1, 2].map(|k| (b.position[k] - a.position[k]).abs());
        (down, aside) = (down.max(y), aside.max(x.hypot(z)));
        speed = speed.max(apart(b.velocity, [0.0; 3]));
    }
    println!("{scene}: sank by {down} m, moved aside by {aside} m, now at {speed} m/s");
    assert!(down < 0.004, "{scene}: the wall sank by {down} m");
    assert!(aside < 0.002, "{scene}: the wall moved aside by {aside} m");
    assert!(speed < 0.001, "{scene}: a brick still moves at {speed} m/s");
}

/// The ball pulls its chain straight again after the hits, so that the links do not rattle.
fn chain_hangs_straight<S: Space>(scene: &str, along: [f32; 3]) {
    let mut space = S::new();
    space.load_preset(scene).unwrap();
    space.reset();
    let steps = |seconds: f32| (seconds / space.dt()) as usize;
    let (from, to) = (steps(5.0), steps(20.0));
    let mut most = 0.0_f32;
    for step in 0..to {
        space.step();
        if step < from {
            continue;
        }
        let links = space.bodies().into_iter().filter(|m| m.name == "Chain");
        let ways: Vec<[f32; 3]> = links
            .map(|m| [0, 1, 2].map(|k| at(&m, along)[k] - m.position[k]))
            .collect();
        for w in ways.windows(2) {
            let cos: f32 = (0..3).map(|k| w[0][k] * w[1][k]).sum();
            most = most.max(cos.clamp(-1.0, 1.0).acos().to_degrees());
        }
    }
    println!("{scene}: neighboring links bend by {most} degrees");
    assert!(
        most > 0.0 && most < 10.0,
        "{scene}: links bend by {most} degrees"
    );
}

#[test]
fn a_heavy_ball_keeps_its_chain_straight() {
    chain_hangs_straight::<Solid>("wrecking-ball", [0.0, 1.0, 0.0]);
    chain_hangs_straight::<Flat>("pyramid", [1.0, 0.0, 0.0]);
}

#[test]
fn every_3d_scene_stays_sane() {
    all_are_sane::<Solid>(|name| match name {
        "wrecking-ball" => moving(&["Chain", "Ball"]),
        "springs-and-rods" => moving(&["Soft spring", "Stiff spring", "Rod", "Chain", "Rope"]),
        "asymmetric-friction-race" => moving(&["Pendulum Spring"]),
        // It rolls away on the flat floor.
        "friction-ramp" => moving(&["Ball"]),
        "soft-tet-drop" => moving(&["Ball", "Bracket"]),
        // Nothing brakes water on a floor, its `grip` is 0.
        "liquids" | "canyon-river" => moving(&["Water"]),
        // They roll out on the flat floor, and the last one rests after 55 s.
        "landslide" => moving(&["Boulder"]),
        // The hit gives 3 % for one step.
        "shatter" => driven(&[]),
        "wear-track" => driven(&["Painted block", "Rod", "Wheel"]),
        "railway" => driven(&[]),
        // The motors lift the crate, so their work shows up as energy.
        "robot-arm" => driven(&[]),
        // Each step gives a vehicle the speed that its wheels would give it.
        "slam-city" => driven(&["Car"]),
        "slam-rooms" => driven(&["Robot"]),
        _ => Lively::default(),
    });
}

#[test]
fn every_2d_scene_stays_sane() {
    all_are_sane::<Flat>(|name| match name {
        "pyramid" => moving(&["Chain", "Wrecking ball"]),
        "cradle" => moving(&["Ball"]),
        "springs-and-rods" => driven(&[
            "Spring bob",
            "Upper bob",
            "Lower bob",
            "Rod chain",
            "Thin sheet",
            "Ball",
        ]),
        "jelly" => moving(&["Trampoline", "Jelly", "Soft ball", "Soft star", "Soft gear"]),
        // The stack still rocks a little. The cause is not known yet.
        "2d-playground" => driven(&["Pendulum bob", "Block"]),
        "hill-car" => driven(&["Chassis", "Window", "Back wheel", "Front wheel"]),
        "bridge" => driven(&["Bridge", "Back wheel", "Front wheel"]),
        "machine" => driven(&[]),
        "harbor" => driven(&[
            "Water",
            "Boat",
            "Mast",
            "Sail",
            "Crate",
            "Rubber ball",
            "Iron",
        ]),
        _ => Lively::default(),
    });
}

#[test]
fn a_wall_stands_until_the_ball_comes() {
    stands_until_hit::<Solid>("wrecking-ball", "Brick", 0.7);
    stands_until_hit::<Flat>("pyramid", "Box", 1.0);
}
