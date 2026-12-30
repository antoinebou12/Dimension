//! The recorded motion as a table for spreadsheets and scripts.

use crate::ExchangeError;
use crate::check::check;
use crate::pose::{Affine, Motion, Vec3, quat_dot, sub, wide};
use crate::stage::Stage;
use std::fmt::Write;

/// Writes one row for each moving node at each time, with places in the world.
///
/// The velocity is the way between the neighbors in time, divided by the time. The place of a soft
/// body is the average of its corners. Without a recording, there is one row for each body, as it is
/// now and without a velocity.
pub fn write_csv(stage: &Stage) -> Result<String, ExchangeError> {
    check(stage)?;
    let motion = Motion::new(stage);
    let bends = |i: usize| {
        motion
            .track(i)
            .is_some_and(|track| !track.positions.is_empty())
    };
    let times = stage.clip.as_ref().map_or(&[][..], |clip| &clip.times);
    let mut out = String::from("time,node,name,visible,x,y,z,qx,qy,qz,qw,vx,vy,vz\n");

    let mut row = |time: f32, i: usize, visible: bool, center: Vec3, place: &Affine, v: &str| {
        let name = &stage.nodes[i].name;
        let name = if name.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", name.replace('"', "\"\""))
        } else {
            name.clone()
        };
        let [x, y, z] = center.map(|x| x as f32);
        let q = place.rotation();
        // The same rotation could have two signs.
        let side = if quat_dot(q, [0.0, 0.0, 0.0, 1.0]) < 0.0 {
            -1.0
        } else {
            1.0
        };
        let [qx, qy, qz, qw] = q.map(|c| (side * c) as f32 + 0.0);
        let visible = u8::from(visible);
        let _ = writeln!(
            out,
            "{time},{i},{name},{visible},{x},{y},{z},{qx},{qy},{qz},{qw},{v}"
        );
    };

    if times.is_empty() {
        for (i, place) in motion.world(None).iter().enumerate() {
            let node = &stage.nodes[i];
            if node.body.is_some() {
                row(0.0, i, node.visible, place.shift, place, ",,");
            }
        }
        return Ok(out);
    }

    let moving: Vec<usize> = (0..stage.nodes.len())
        .filter(|&i| motion.moves(i) || bends(i))
        .collect();
    let center = |i: usize, time: usize, place: &Affine| match motion.track(i) {
        Some(track) if bends(i) && !track.positions[time].is_empty() => {
            let corners = &track.positions[time];
            let sum = corners.iter().fold([0.0; 3], |sum, &p| {
                let p = wide(p);
                [0, 1, 2].map(|k| sum[k] + p[k])
            });
            place.point(sum.map(|x| x / corners.len() as f64))
        }
        _ => place.shift,
    };
    let places: Vec<Vec<(Vec3, Affine)>> = (0..times.len())
        .map(|time| {
            let world = motion.world(Some(time));
            let place = |&i: &usize| (center(i, time, &world[i]), world[i]);
            moving.iter().map(place).collect()
        })
        .collect();
    for (k, &time) in times.iter().enumerate() {
        let (before, after) = (k.saturating_sub(1), (k + 1).min(times.len() - 1));
        let span = f64::from(times[after]) - f64::from(times[before]);
        for (j, &i) in moving.iter().enumerate() {
            let (center, place) = &places[k][j];
            let way = sub(places[after][j].0, places[before][j].0);
            let [vx, vy, vz] = way.map(|x| if span > 0.0 { (x / span) as f32 } else { 0.0 });
            let visible = motion.track(i).and_then(|track| track.visible.get(k));
            let visible = *visible.unwrap_or(&stage.nodes[i].visible);
            row(time, i, visible, *center, place, &format!("{vx},{vy},{vz}"));
        }
    }
    Ok(out)
}
