//! Local elevations of Hills and the brushes that change them.

use super::document::{Kind, Node};
use crate::command::{Brush, Command};
use physics::flat::{sin_cos, vec2};
use std::f32::consts::TAU;

const MIN: f32 = -0.99;

pub(crate) fn validate(samples: &[[f32; 2]], top: &[[f32; 2]]) -> Result<(), String> {
    if samples.len() != top.len()
        || samples
            .iter()
            .zip(top)
            .any(|([x, y], p)| *x != p[0] || !y.is_finite() || *y < MIN)
    {
        return Err(format!(
            "Use the exported Hills grid ({} rows) and finite elevations of at least {MIN} m",
            top.len()
        ));
    }
    Ok(())
}

fn count(w: f32) -> usize {
    ((w / 0.4) as usize).clamp(8, 200)
}

fn base(node: &Node) -> Result<Vec<[f32; 2]>, String> {
    let Kind::Hills {
        size: [w, h],
        waves,
        seed,
        ..
    } = node.kind
    else {
        return Err("Select a Hills object".into());
    };
    if !(w.is_finite() && w > 0. && h.is_finite() && h >= 0. && waves.is_finite()) {
        return Err("Hills need finite waves, positive width and nonnegative height".into());
    }
    let count = count(w);
    let flat = (0.12 * w).min(5.0);
    let phase = |k: u32| (seed.wrapping_mul(2_654_435_761).rotate_left(7 * k) % 628) as f32 * 0.01;
    let height = |t: f32| {
        let wave = |k: u32, f: f32| sin_cos(TAU * waves * f * t + phase(k)).0;
        let sum = 0.5 + 0.28 * wave(0, 1.0) + 0.14 * wave(1, 2.3) + 0.06 * wave(2, 4.1);
        let edge = ((t.min(1.0 - t) * w - flat) / flat).clamp(0.0, 1.0);
        sum.clamp(0.0, 1.0) * edge * edge * (3.0 - 2.0 * edge)
    };

    Ok((0..=count)
        .map(|i| {
            let t = i as f32 / count as f32;
            [w * (t - 0.5), h * height(t)]
        })
        .collect())
}

pub(crate) fn samples(node: &Node) -> Result<Vec<[f32; 2]>, String> {
    let mut top = base(node)?;
    evaluate(node, &mut top)?;
    Ok(top)
}

fn evaluate(node: &Node, top: &mut [[f32; 2]]) -> Result<(), String> {
    let Kind::Hills { offsets, .. } = &node.kind else {
        unreachable!()
    };
    if !offsets.is_empty() && offsets.len() != top.len() {
        return Err(format!("Hills need {} offsets or none", top.len()));
    }
    let mut previous = f32::NEG_INFINITY;
    for (i, [x, y]) in top.iter_mut().enumerate() {
        *y += offsets.get(i).copied().unwrap_or_default();
        if !(*x > previous && x.is_finite() && y.is_finite()) {
            return Err("Hills need finite elevations and increasing x".into());
        }
        *y = y.max(MIN);
        previous = *x;
    }
    Ok(())
}

pub(super) fn resize(node: &mut Node) {
    let Kind::Hills { offsets, size, .. } = &mut node.kind else {
        return;
    };
    let n = count(size[0]);
    if offsets.is_empty() || offsets.len() == n + 1 {
        return;
    }
    let last = offsets.len() - 1;
    *offsets = (0..=n)
        .map(|i| {
            let pos = i * last;
            let a = offsets[pos / n];
            let b = offsets[(pos / n + 1).min(last)];
            a + (b - a) * ((pos % n) as f32 / n as f32)
        })
        .collect();
}

pub(super) fn change(node: &mut Node, command: &Command, sampled: bool) -> Result<bool, String> {
    let mut grid = base(node)?;
    let mut top = grid.clone();
    evaluate(node, &mut top)?;
    let original = top.clone();
    let mut clamped = false;
    match command {
        Command::SetProfile { samples, .. } => {
            if samples.is_empty() {
                if let Kind::Hills { offsets, .. } = &mut node.kind {
                    offsets.clear()
                }
                return Ok(false);
            }
            validate(samples, &top)?;
            top.clone_from(samples);
        }
        Command::Sculpt {
            points,
            brush,
            radius,
            amount,
            ..
        } => {
            let radius = radius.unwrap_or(1.);
            let blend = matches!(brush, Brush::Flatten | Brush::Smooth);
            let amount = amount.unwrap_or(if blend { 0.5 } else { 0.25 * radius });
            if !(0. < radius
                && radius < 1e4
                && (0.0..1e4).contains(&amount)
                && (!blend || amount <= 1.))
            {
                return Err("Radius must be in (0, 10000) m, amount in [0, 10000) m or [0, 1] for Smooth and Flatten".into());
            }
            let t = node.transform;
            let [sx, sy] = t.scale;
            if !t.scale.iter().all(|s| s.is_finite() && *s >= 0.001) {
                return Err("Hills scale must be finite and at least 0.001".into());
            }
            if !(1..=4096).contains(&points.len()) {
                return Err("Sculpt needs 1 to 4096 points".into());
            }
            let local = points
                .iter()
                .map(|&[x, y, z]| {
                    let p = t.undo(vec2(x, y));
                    if z != 0. || !p.x.is_finite() || !p.y.is_finite() {
                        return Err("Use finite world points [x, y, 0] for Hills");
                    }
                    Ok(p)
                })
                .collect::<Result<Vec<_>, _>>()?;
            let level = local[0].y;
            let mut scratch = Vec::new();
            let dab = |x: f32| {
                let r = radius / sx;
                let start = top.partition_point(|p| p[0] < x - r);
                let end = top.partition_point(|p| p[0] <= x + r);
                if *brush == Brush::Smooth {
                    scratch.clear();
                    scratch.extend(
                        top[start.saturating_sub(1)..(end + 1).min(top.len())]
                            .iter()
                            .map(|p| p[1]),
                    );
                }
                for (i, sample) in top.iter_mut().enumerate().take(end).skip(start) {
                    let [px, y] = *sample;
                    let w = (1. - ((px - x) / r).powi(2)).max(0.).powi(2);
                    let delta = match brush {
                        Brush::Raise => 1. / sy,
                        Brush::Lower => -1. / sy,
                        Brush::Flatten => level - y,
                        Brush::Smooth => {
                            let j = i - start.saturating_sub(1);
                            (scratch[j.saturating_sub(1)] + scratch[(j + 1).min(scratch.len() - 1)])
                                * 0.5
                                - y
                        }
                    };
                    let next = y + w * amount * delta;
                    clamped |= next < MIN;
                    sample[1] = next.max(MIN);
                }
            };
            paint_path(&local, t.scale, radius, sampled, dab)?;
            // A batch of overlapping pointer samples can otherwise lift a wheel in one step.
            if sampled {
                for (p, old) in top.iter_mut().zip(&original) {
                    let limit = old[1] + 0.05 / sy;
                    if p[1] > limit {
                        p[1] = limit;
                        clamped = true;
                    }
                }
            }
        }
        _ => return Err("Expected a Hills edit".into()),
    }
    let Kind::Hills { offsets, .. } = &mut node.kind else {
        unreachable!()
    };
    for (i, p) in top.iter().enumerate() {
        if *p != original[i] {
            if offsets.is_empty() {
                offsets.resize(top.len(), 0.)
            }
            offsets[i] = p[1] - grid[i][1];
        }
    }
    if offsets.iter().all(|v| *v == 0.) {
        offsets.clear()
    }
    evaluate(node, &mut grid)?;
    Ok(clamped)
}

fn paint_path(
    local: &[physics::flat::Vec2],
    [sx, sy]: [f32; 2],
    radius: f32,
    sampled: bool,
    mut dab: impl FnMut(f32),
) -> Result<(), String> {
    if sampled {
        for p in local {
            dab(p.x)
        }
    } else {
        // Measure arc length in world metres even under nonuniform scale.
        let step = f64::from(radius) * 0.25;
        let mut remaining = step;
        let mut budget = 4095;
        dab(local[0].x);
        for pair in local.windows(2) {
            let d = pair[1] - pair[0];
            let len = f64::from(d.x * sx).hypot(f64::from(d.y * sy));
            if !len.is_finite() {
                return Err("Stroke exceeds world range".into());
            }
            while remaining <= len {
                if budget == 0 {
                    return Err(
                        "Stroke exceeds 4096 dabs. Use a larger radius or a shorter path".into(),
                    );
                }
                budget -= 1;
                dab(pair[0].x + d.x * (remaining / len) as f32);
                remaining += step;
            }
            remaining -= len;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use parse::json::{FromJson, ToJson};

    fn hill() -> Node {
        Node::new(
            1,
            "Hill",
            Kind::Hills {
                size: [4., 0.],
                waves: 3.,
                seed: 4,
                offsets: vec![],
            },
        )
    }
    fn sculpt(points: Vec<[f32; 3]>, brush: Brush) -> Command {
        Command::Sculpt {
            id: Some(1),
            points,
            brush,
            radius: Some(1.),
            amount: Some(0.5),
        }
    }

    #[test]
    fn overlapping_dabs_limit_the_total_rise_in_world_metres() {
        let mut n = hill();
        n.transform.scale = [1., 2.];
        let cmd = sculpt(vec![[0.; 3]; 10], Brush::Raise);
        assert!(change(&mut n, &cmd, true).unwrap());
        assert_eq!(samples(&n).unwrap()[5][1], 0.025);
    }

    #[test]
    fn click_uses_world_metres_and_stops_above_bottom() {
        let mut n = hill();
        n.transform.scale = [2., 4.];
        n.transform.position = [3., -7.];
        n.transform.rotation = 90.;
        let point = [3., -7., 0.];
        let cmd = sculpt(vec![point; 10], Brush::Lower);
        assert!(!change(&mut n, &cmd, false).unwrap());
        let top = samples(&n).unwrap();
        assert_eq!(top[5], [0., -0.125]);
        assert!((top[6][1] + 0.125 * (1_f32 - 0.8 * 0.8).powi(2)).abs() < 1e-6);
        assert_eq!(top[7][1], 0.);
        for _ in 0..8 {
            change(&mut n, &cmd, false).unwrap();
        }
        assert!(change(&mut n, &cmd, false).unwrap());
        assert_eq!(samples(&n).unwrap()[5][1], MIN);
    }

    #[test]
    fn flatten_uses_initial_local_level_on_a_rotated_hill() {
        let mut n = hill();
        n.transform.scale = [2., 3.];
        n.transform.rotation = 90.;
        n.transform.position = [2., 5.];
        // Flatten downward so the upward displacement limit does not mask the falloff.
        let points = [[-2., -0.6], [-1., 1.0]].map(|p| {
            let world = n.transform.apply(p.into());
            [world.x, world.y, 0.]
        });
        let cmd = sculpt(points.to_vec(), Brush::Flatten);
        change(&mut n, &cmd, true).unwrap();
        let result = samples(&n).unwrap();
        assert!((result[0][1] + 0.3).abs() < 1e-5);
        assert!((result[2][1] + 0.3 * (1_f32 - 0.4 * 0.4).powi(2)).abs() < 1e-5);
        assert_eq!(result.last().unwrap()[1], 0.);
        let before = n.clone();
        let excessive = sculpt(vec![[0.; 3], [1e5, 0., 0.]], Brush::Lower);
        assert!(change(&mut n, &excessive, false).is_err());
        assert_eq!(before, n);
    }

    #[test]
    fn arc_length_carries_across_events_in_both_directions() {
        let path = |xs: &[f32]| {
            let mut n = hill();
            let points = xs.iter().map(|x| [*x, 0., 0.]).collect();
            change(&mut n, &sculpt(points, Brush::Raise), false).unwrap();
            samples(&n).unwrap()
        };
        let a = path(&[-1., 1.]);
        for b in [path(&[-1., -0.875, -0.375, 0.125, 1.]), path(&[1., -1.])] {
            for (p, q) in a.iter().zip(b) {
                assert!((p[1] - q[1]).abs() < 1e-5)
            }
        }
    }

    #[test]
    fn hill_car_round_trips_final_heights_on_a_nonzero_base() {
        let doc = super::super::scene("hill-car").unwrap();
        let hill = doc
            .nodes
            .iter()
            .find(|n| matches!(n.kind, Kind::Hills { .. }))
            .unwrap();
        let mut n = hill.as_ref().clone();
        let mut data = samples(&n).unwrap();
        assert_eq!(data.len(), 176);
        assert_eq!(data[0], [-35., 0.]);
        assert_eq!(data[175], [35., 0.]);
        assert!(data[88][1] > 0.);
        data[88][1] = MIN;
        change(
            &mut n,
            &Command::SetProfile {
                id: None,
                samples: data.clone(),
            },
            false,
        )
        .unwrap();
        let reopened: Node = parse::json::from_str(&n.to_json().to_string()).unwrap();
        for ([x, y], expected) in samples(&reopened).unwrap().into_iter().zip(data) {
            assert_eq!(x, expected[0]);
            assert!((y - expected[1]).abs() <= 1e-5);
        }
    }

    #[test]
    fn old_json_import_smoothing_resize_and_clear() {
        let old = hill().to_json();
        assert!(!old.to_string().contains("offsets"));
        let mut n = Node::from_json(old).unwrap();
        let set = |samples| Command::SetProfile { id: None, samples };
        let mut data = samples(&n).unwrap();
        data[5][1] = 1.;
        change(&mut n, &set(data.clone()), false).unwrap();
        assert_eq!(samples(&n).unwrap(), data);
        data[4][0] = 0.;
        let before = n.clone();
        assert!(change(&mut n, &set(data), false).is_err());
        assert_eq!(n, before);
        change(&mut n, &sculpt(vec![[0.; 3]], Brush::Smooth), false).unwrap();
        let top = samples(&n).unwrap();
        assert_eq!(top[5][1], 0.5);
        assert!((top[4][1] - top[6][1]).abs() < 1e-6);
        if let Kind::Hills { size, .. } = &mut n.kind {
            size[0] = 8.
        }
        resize(&mut n);
        assert_eq!(samples(&n).unwrap()[10][1], 0.5);
        change(&mut n, &set(vec![]), false).unwrap();
        assert_eq!(samples(&n).unwrap(), base(&n).unwrap());
    }
}
