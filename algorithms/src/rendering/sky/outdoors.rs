//! Skies over a plain with hills.
//!
//! The light of the air comes from [`Air`], and the clouds from [`Clouds`]. Overcast skies follow
//! P. Moon and D. Spencer, *Illumination from a Non-uniform Sky*, 1942.

use super::air::{Air, Dome};
use super::clouds::{Clouds, Seen, noise};
use super::land::{Hills, Land, Surroundings};
use super::presets::{Scene, smooth, toward};
use super::{Disk, Weather};
use crate::rendering::float3::{F3, f3};
use std::f32::consts::{PI, TAU};
use std::rc::Rc;

/// Distance from the middle of the sun or the moon at which its disk ends, in radians.
const SUN: f32 = 0.00465;

/// Light of the whole sky on the ground.
fn on_ground(dome: &Dome) -> F3 {
    const WAYS: usize = 64;
    let mut sum = F3::ZERO;
    for i in 0..WAYS {
        let y = (i as f32 + 0.5) / WAYS as f32;
        let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
        let flat = (1.0 - y * y).sqrt();
        sum += dome.look(f3(flat * cos, y, flat * sin)) * y;
    }
    sum * (TAU / WAYS as f32)
}

fn disk(direction: F3, tint: F3, strength: f32, radius: f32) -> Option<Disk> {
    Some(Disk {
        direction: direction.into(),
        irradiance: (tint * (strength / tint.largest())).into(),
        radius,
    })
}

const FOREST: F3 = f3(0.035, 0.055, 0.025);
const ROCK: F3 = f3(0.11, 0.10, 0.085);

/// Three rows of hills. `tall` is 1 for the highest ones in these skies.
fn mountains(seed: u32, tall: f32) -> Vec<Hills> {
    vec![
        Hills {
            count: 9.0,
            low: 0.002,
            high: 0.028,
            sharp: false,
            seed,
            far: 2.5,
            color: FOREST,
        },
        Hills {
            count: 13.0,
            low: 0.010,
            high: 0.010 + 0.050 * tall,
            sharp: false,
            seed: seed + 5,
            far: 9.0,
            color: FOREST.mix(ROCK, 0.3),
        },
        Hills {
            count: 11.0,
            low: 0.015,
            high: 0.015 + 0.100 * tall,
            sharp: true,
            seed: seed + 11,
            far: 26.0,
            color: ROCK,
        },
    ]
}

/// A plain with clouds above it, a sun, and light that makes a white floor as bright as `level`.
fn open_land(sun: F3, haze: f32, land: (Vec<Hills>, F3), clouds: Clouds, level: [f32; 2]) -> Scene {
    let air = Air::new(haze);
    let dome = Rc::new(air.dome(sun));
    let direct = air.sunlight(0.0, sun.y);
    let around = Surroundings {
        hills: land.0,
        plain: land.1,
        sun,
        direct,
        sky: on_ground(&dome),
        lost: air.lost(),
        tint: F3::ONE,
    };
    let land = Land::new(around, |d| dome.look(d));
    let sky = Rc::clone(&dome);
    let clear = move |d: F3| sky.look(d);
    let look = move |clouds: &Clouds, d: F3| clouds.look(d, sun, &air, &dome);
    let [level, strength] = level;
    let mut scene = Scene::cloudy(clear, clouds, look, level);
    scene.land = Some(land);
    if direct.largest() > 0.0 {
        scene.disk = disk(sun, direct, strength, SUN);
    }
    scene
}

fn heaps(cover: f32) -> Clouds {
    Clouds {
        low: 1.3,
        high: 2.6,
        cover,
        thick: 40.0,
        scale: 5.0,
        stretch: [1.0, 1.0],
        torn: 0.9,
        offset: f3(0.31, 0.0, 0.12),
        sun: F3::ONE * 0.45,
        glare: 0.2,
    }
}

/// A blue sky with a few white clouds.
pub(super) fn day() -> Scene {
    let land = (mountains(3, 0.8), f3(0.17, 0.17, 0.115));
    open_land(toward(-58.0, 46.0), 0.0065, land, heaps(0.17), [0.36, 3.3])
}

/// A low sun behind mountains and thin clouds.
pub(super) fn golden_hour() -> Scene {
    let land = (mountains(21, 0.45), f3(0.17, 0.14, 0.10));
    let clouds = Clouds {
        low: 4.6,
        high: 5.6,
        cover: 0.39,
        thick: 2.6,
        scale: 9.0,
        stretch: [0.55, 1.5],
        torn: 0.75,
        offset: f3(0.215, 0.1, 0.319),
        sun: F3::ONE * 0.5,
        glare: 10.0,
    };
    open_land(toward(24.0, 5.2), 0.011, land, clouds, [0.22, 5.0])
}

/// Any height of the sun, haze and clouds.
pub(super) fn weather(of: &Weather) -> Scene {
    let land = (mountains(3, 0.6), f3(0.17, 0.16, 0.11));
    let sun = toward(12.0, of.sun);
    let level = 0.10 + 0.26 * smooth(-6.0, 30.0, of.sun);
    let mut scene = open_land(sun, of.haze, land, heaps(of.cover), [level, 4.0]);
    scene.stars = 0.6 * smooth(-4.0, -10.0, of.sun);
    scene
}

/// Some minutes after the sun went down.
pub(super) fn blue_hour() -> Scene {
    let sun = toward(18.0, -4.5);
    let air = Air::new(0.006);
    let dome = Rc::new(air.dome(sun));
    // A camera that is set for daylight shows it bluer than it is.
    let tint = f3(0.62, 0.92, 1.10);
    let around = Surroundings {
        hills: mountains(40, 0.7),
        plain: f3(0.10, 0.10, 0.10),
        sun,
        direct: F3::ZERO,
        sky: on_ground(&dome),
        lost: air.lost(),
        tint,
    };
    let land = Land::new(around, |d| dome.look(d));
    let clouds = Clouds {
        low: 7.0,
        high: 7.8,
        cover: 0.40,
        thick: 2.2,
        scale: 13.0,
        stretch: [0.4, 1.6],
        torn: 0.8,
        offset: f3(0.31, 0.1, 0.792),
        sun: F3::ONE * 0.6,
        glare: 10.0,
    };
    let sky = Rc::clone(&dome);
    let clear = move |d: F3| sky.look(d) * tint;
    let look = move |clouds: &Clouds, d: F3| {
        let seen = clouds.look(d, sun, &air, &dome);
        Seen {
            light: seen.light * tint,
            ..seen
        }
    };
    let mut scene = Scene::cloudy(clear, clouds, look, 0.13);
    scene.land = Some(land);
    scene.stars = 0.12;
    scene
}

/// Light from everywhere, brightest above.
pub(super) fn overcast() -> Scene {
    let air = Air::new(0.03);
    let gray = |up: f32| f3(0.93, 0.97, 1.04) * ((1.0 + 2.0 * up) / 3.0);
    let around = Surroundings {
        hills: mountains(14, 0.8),
        plain: f3(0.14, 0.145, 0.115),
        sun: f3(0.0, 1.0, 0.0),
        direct: F3::ZERO,
        sky: gray(0.6) * PI,
        lost: air.lost(),
        tint: F3::ONE,
    };
    let light = move |d: F3| {
        // A ceiling at one kilometer that bends down with the earth.
        let far = 1.0 / (d.y + 0.045);
        let (x, z) = (0.16 * d.x * far, 0.16 * d.z * far);
        let folds = noise().at([0.33 * x, 0.2, 0.55 * z]) - 0.5;
        let lumps = noise().at([1.1 * x + 0.3 * folds, 0.45, 1.6 * z]) - 0.5;
        let fine = noise().at([3.7 * x, 0.8 + 0.2 * lumps, 4.9 * z]) - 0.5;
        let deep = 0.42 * folds + 0.26 * lumps + 0.09 * fine;
        let soft = smooth(0.02, 0.22, d.y);
        gray(d.y.max(0.12)) * (1.0 + soft * deep)
    };
    let mut scene = Scene::new(light, 0.9);
    scene.land = Some(Land::new(around, |_| gray(0.12)));
    scene
}

/// The moon and stars over mountains. Moonlight is sunlight, only half a million times weaker.
pub(super) fn moonlight() -> Scene {
    let moon = toward(-34.0, 38.0);
    let air = Air::new(0.004);
    let dome = Rc::new(air.dome(moon));
    let direct = air.sunlight(0.0, moon.y);
    let around = Surroundings {
        hills: mountains(33, 1.0),
        plain: f3(0.13, 0.13, 0.12),
        sun: moon,
        direct,
        sky: on_ground(&dome),
        lost: air.lost(),
        tint: F3::ONE,
    };
    let clouds = Clouds {
        low: 3.4,
        high: 4.2,
        cover: 0.22,
        thick: 2.6,
        scale: 7.0,
        stretch: [0.7, 1.4],
        torn: 0.8,
        offset: f3(0.77, 0.1, 0.014),
        sun: f3(0.40, 0.68, 1.0) * 0.15,
        glare: 10.0,
    };
    // The plane of the galaxy, across the sky.
    let galaxy = f3(0.55, 0.45, 0.70).unit();
    let glow = |up: f32| f3(1.0, 0.62, 0.34) * (0.020 * (-22.0 * up).exp());
    let land = Land::new(around, |d| dome.look(d) + glow(0.0));
    let sky = Rc::clone(&dome);
    let clear = move |d: F3| {
        let away = d.dot(galaxy);
        let dust = noise().at([0.6 * d.x, 0.6 * d.y, 0.6 * d.z])
            * noise().at([1.9 * d.x, 1.9 * d.y, 1.9 * d.z]);
        let stars = f3(0.85, 0.9, 1.0) * ((-28.0 * away * away).exp() * (0.004 + 0.022 * dust));
        sky.look(d) + stars * smooth(0.0, 0.3, d.y) + glow(d.y)
    };
    let look = move |clouds: &Clouds, d: F3| clouds.look(d, moon, &air, &dome);
    let mut scene = Scene::cloudy(clear, clouds, look, 0.022);
    scene.land = Some(land);
    // The moon looks larger than it is, so it is drawn a bit larger.
    scene.disk = disk(moon, direct.mix(f3(0.62, 0.80, 1.0), 0.8), 0.34, 2.2 * SUN);
    scene.stars = 1.0;
    scene
}
