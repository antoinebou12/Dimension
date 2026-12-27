use algorithms::simulation::mpm::*;

const G: f32 = 9.81;

fn all_materials() -> [Material; 5] {
    [
        Material::jelly(),
        Material::snow(),
        Material::sand(),
        Material::paste(),
        Material::water(),
    ]
}

fn mean(world: &Mpm, value: impl Fn(&Particle) -> f32) -> f32 {
    world.particles.iter().map(value).sum::<f32>() / world.particles.len() as f32
}

fn top(world: &Mpm) -> f32 {
    world
        .particles
        .iter()
        .fold(0.0, |top, p| top.max(p.place[1]))
}

/// Gravity in a box that is tilted by an angle, so that things slide to the right.
fn tilted(angle: f32) -> [f32; 2] {
    [G * angle.sin(), -G * angle.cos()]
}

#[test]
fn weights_share_everything_and_keep_the_middle() {
    for k in 0..=20 {
        let at = 0.5 + k as f32 / 20.0;
        let w = weights(at);
        let sum: f32 = w.iter().sum();
        let middle = w[1] + 2.0 * w[2];
        // With this, the matrix that turns sums into slopes is the number 4.
        let spread: f32 = w
            .iter()
            .enumerate()
            .map(|(i, w)| w * (i as f32 - at).powi(2))
            .sum();
        assert!(
            (sum - 1.0).abs() < 1e-6 && (middle - at).abs() < 1e-6 && (spread - 0.25).abs() < 1e-6
        );
        assert!(w.iter().all(|&w| w >= 0.0));
    }
}

/// Mass times speed, and mass times speed around a point, with the turning of the particles themselves.
fn momentum(world: &Mpm) -> [f64; 3] {
    let cell = f64::from(world.size()[1] / 40.0);
    let mut sum = [0.0; 3];
    for p in &world.particles {
        let mass = f64::from(world.materials()[p.material].density * world.area());
        let ([x, y], [u, v]) = (p.place.map(f64::from), p.speed.map(f64::from));
        let turning = f64::from(p.change[2] - p.change[1]) * cell * cell / 4.0;
        for (s, add) in sum.iter_mut().zip([u, v, x * v - y * u + turning]) {
            *s += mass * add;
        }
    }
    sum
}

#[test]
fn a_crash_in_the_air_keeps_momentum_and_turning() {
    for material in all_materials() {
        let mut world = Mpm::new(60, 40, 0.025);
        world.gravity = [0.0; 2];
        let (a, b) = (
            world.add_material(material),
            world.add_material(Material::jelly()),
        );
        world.add_ball(a, [0.5, 0.45], 0.1, [2.0, 0.0]);
        world.add_ball(b, [0.8, 0.55], 0.12, [-1.0, 0.5]);
        let own = |world: &Mpm| mean(world, |p| if p.material == a { p.speed[0] } else { 0.0 });
        let (before, speed) = (momentum(&world), own(&world));
        for _ in 0..12 {
            world.advance(1.0 / 60.0);
        }
        assert!(own(&world) < 0.8 * speed, "they met");
        let after = momentum(&world);
        for (old, new) in before.iter().zip(after) {
            assert!(
                (old - new).abs() < 2e-3 * before[0].abs(),
                "{before:?} became {after:?}"
            );
        }
    }
}

#[test]
fn everything_falls_at_the_same_rate() {
    let mut world = Mpm::new(80, 80, 0.025);
    world.discs.push(Disc {
        center: [1.8, 0.1],
        radius: 0.05,
        speed: [0.0; 2],
    });
    for (k, material) in all_materials().into_iter().enumerate() {
        let number = world.add_material(material);
        let x = 0.1 + 0.35 * k as f32;
        world.add_block(number, [x, 1.6], [x + 0.2, 1.8]);
    }
    for _ in 0..24 {
        world.advance(1.0 / 60.0);
    }
    for p in &world.particles {
        assert!(
            p.speed[0].abs() < 2e-3 && (p.speed[1] + 0.4 * G).abs() < 5e-3,
            "{p:?}"
        );
    }
}

/// For tiny stretches, all solids follow the law of Hooke with the same two numbers.
#[test]
fn small_stretches_follow_hooke() {
    let world = Mpm::new(4, 4, 0.1);
    assert!(world.particles.is_empty());
    for material in all_materials().into_iter().filter(|m| m.shear > 0.0) {
        for [xx, xy, yy] in [[-1.0, 0.0, -0.4], [-1.0, 0.2, -1.0], [-0.6, -0.15, -0.8]] {
            let tiny = 2e-3;
            let mut p = Particle::new([0.0; 2], [0.0; 2], 0, material.law);
            // Half of the shear strain is on each side of the diagonal.
            p.change = [tiny * xx, tiny * xy, tiny * xy, tiny * yy];
            material.deform(&mut p, 1.0);
            let both = material.bulk * (xx + yy);
            let hooke = [
                2.0 * material.shear * xx + both,
                2.0 * material.shear * xy,
                2.0 * material.shear * yy + both,
            ];
            for (found, wanted) in material.stress(&p).iter().zip(hooke) {
                assert!(
                    (found / tiny - wanted).abs()
                        < 0.03 * material.sound().powi(2) * material.density,
                    "{material:?}: {found}, not {}",
                    wanted * tiny
                );
            }
        }
    }
}

#[test]
fn turning_costs_nothing_and_turns_the_stress() {
    for material in all_materials().into_iter().filter(|m| m.shear > 0.0) {
        let mut p = Particle::new([0.0; 2], [0.0; 2], 0, material.law);
        p.shape = [0.99, 0.004, 0.985];
        let [xx, xy, yy] = material.stress(&p);
        let steps = 2000;
        let angle = 1.0_f32;
        // Small steps of a turn. Each one is a tiny bit too long, so many are needed.
        p.change = [0.0, -angle, angle, 0.0];
        for _ in 0..steps {
            material.deform(&mut p, 1.0 / steps as f32);
        }
        let (c, s) = (angle.cos(), angle.sin());
        let wanted = [
            c * c * xx - 2.0 * c * s * xy + s * s * yy,
            c * s * (xx - yy) + (c * c - s * s) * xy,
            s * s * xx + 2.0 * c * s * xy + c * c * yy,
        ];
        let size = xx.abs().max(yy.abs());
        for (found, wanted) in material.stress(&p).iter().zip(wanted) {
            assert!(
                (found - wanted).abs() < 0.06 * size,
                "{material:?}: {found}, not {wanted}"
            );
        }
    }
}

/// A column between smooth walls swings up and down like a spring. The time for one swing is four
/// times the way of the sound through it, and it swings around the height where the weight is held.
#[test]
fn a_column_of_jelly_swings_with_the_speed_of_sound() {
    let mut world = Mpm::new(8, 48, 0.025);
    world.friction = 0.0;
    let jelly = Material::jelly();
    let number = world.add_material(jelly);
    let height = 0.8;
    world.add_block(number, [0.0, 0.0], [0.2, height]);
    // Small forces, so that Hooke still holds.
    world.gravity = [0.0, -0.5];
    let sound = jelly.sound();
    let period = 4.0 * height / sound;
    let frames = 400;
    let mut heights = Vec::new();
    for _ in 0..2 * frames {
        world.advance(period / frames as f32);
        heights.push(top(&world));
    }
    let rest = height - 0.025 / 4.0;
    let sag = 0.5 * height * height / (2.0 * sound * sound);
    let middle = heights.iter().sum::<f32>() / heights.len() as f32;
    assert!(
        (rest - middle - sag).abs() < 0.06 * sag,
        "sinks by {}, not {sag}",
        rest - middle
    );
    // At the end of each period, it is back at the top.
    let lowest = heights[..frames]
        .iter()
        .enumerate()
        .min_by(|a, b| a.1.total_cmp(b.1))
        .unwrap()
        .0;
    assert!(
        (lowest as f32 / frames as f32 - 0.5).abs() < 0.04,
        "lowest at {lowest} of {frames}"
    );
}

/// A layer of sand stays on a slope that is flatter than its angle. On a steeper one, it slides
/// with the part of gravity that friction leaves over. Moving sand has the sine of the angle as its
/// friction, which is less than the tangent that holds it at rest.
#[test]
fn sand_slides_only_on_steep_slopes() {
    let acceleration = |slope: f32, angle: f32| {
        let mut world = Mpm::new(100, 12, 0.025);
        let law = Law::Sand {
            friction: angle.to_radians(),
        };
        let number = world.add_material(Material::solid(1600.0, 120_000.0, 0.2, law));
        world.sticky = true;
        world.add_block(number, [0.0, 0.0], [2.5, 0.2]);
        // The upper part in the middle, far away from both side walls.
        let speed = |world: &Mpm| {
            let far = |p: &&Particle| (p.place[0] - 1.25).abs() < 0.4 && p.place[1] > 0.1;
            let speeds: Vec<f32> = world
                .particles
                .iter()
                .filter(far)
                .map(|p| p.speed[0])
                .collect();
            speeds.iter().sum::<f32>() / speeds.len() as f32
        };
        let mut before = 0.0;
        for frame in 0..20 {
            // The box tilts slowly, so that the sand does not jump.
            world.gravity = tilted(slope.to_radians() * ((frame + 1) as f32 / 6.0).min(1.0));
            world.advance(1.0 / 60.0);
            if frame == 7 {
                before = speed(&world);
            }
        }
        (speed(&world) - before) * 5.0
    };
    for angle in [25.0_f32, 35.0] {
        let flat = acceleration(angle - 5.0, angle);
        assert!(flat < 0.15, "{angle}: {flat}");
        let slope = (angle + 12.0).to_radians();
        let expected = G * (slope.sin() - slope.cos() * angle.to_radians().sin());
        let found = acceleration(angle + 12.0, angle);
        assert!(
            (found - expected).abs() < 0.15 * expected,
            "{angle}: {found}, not {expected}"
        );
    }
}

#[test]
fn calm_water_is_level_and_presses_with_its_depth() {
    let mut world = Mpm::new(24, 16, 0.025);
    // Much thicker than real water, so that it calms down.
    let water = Material {
        law: Law::Liquid { viscosity: 20.0 },
        ..Material::water()
    };
    let number = world.add_material(water);
    world.friction = 0.0;
    world.add_block(number, [0.0, 0.0], [0.3, 0.375]);
    for _ in 0..300 {
        world.advance(1.0 / 60.0);
    }
    // 0.1125 square meters of water in a box that is 0.6 m wide.
    let level = 0.1875;
    for x in [0.05, 0.3, 0.55] {
        let near = |p: &&Particle| (p.place[0] - x).abs() < 0.05;
        // At the surface, half of the neighborhood is air. So the particles there look less crowded
        // than they are, and move up to half a cell closer together.
        let highest = world
            .particles
            .iter()
            .filter(near)
            .fold(0.0_f32, |top, p| top.max(p.place[1]));
        assert!((highest - level).abs() < 0.026, "{highest} at {x}");
        let deep: Vec<&Particle> = world
            .particles
            .iter()
            .filter(near)
            .filter(|p| p.place[1] < 0.12)
            .collect();
        let average = |f: &dyn Fn(&Particle) -> f32| {
            deep.iter().map(|p| f(p)).sum::<f32>() / deep.len() as f32
        };
        // The stress is for the volume at rest, so the fullness brings it back.
        let pressure = average(&|p| {
            let [xx, _, yy] = water.stress(p);
            -p.memory * f32::midpoint(xx, yy)
        });
        let expected = water.density * G * (level - average(&|p| p.place[1]));
        assert!(
            (pressure - expected).abs() < 0.15 * expected,
            "{x}: {pressure}, not {expected}"
        );
    }
}

/// A layer of thick liquid on a slope gets faster from the bottom to the top, and its speed at the
/// top is known exactly.
#[test]
fn honey_flows_down_a_slope_as_fast_as_the_formula_says() {
    let (height, viscosity, slope) = (0.12, 100.0, 0.12_f32);
    let mut world = Mpm::new(130, 12, 0.015);
    let law = Law::Liquid { viscosity };
    let number = world.add_material(Material {
        law,
        ..Material::water()
    });
    world.sticky = true;
    world.add_block(number, [0.0, 0.0], [1.95, height]);
    world.gravity = tilted(slope);
    // Long enough to get to a steady speed, and too short for waves from the side walls.
    for _ in 0..18 {
        world.advance(1.0 / 60.0);
    }
    let fastest = 1000.0 * G * slope.sin() * height * height / (2.0 * viscosity);
    for p in world
        .particles
        .iter()
        .filter(|p| (p.place[0] - 0.975).abs() < 0.1)
    {
        let y = p.place[1] / height;
        let expected = fastest * y * (2.0 - y);
        let found = p.speed[0];
        assert!(
            (found - expected).abs() < 0.1 * fastest,
            "at {y}: {found}, not {expected} of {fastest}"
        );
    }
}

/// Paste that is sheared for a while pushes back with its limit, plus its viscosity times the rate.
#[test]
fn flowing_paste_pushes_back_as_bingham_said() {
    for (yield_stress, viscosity, rate) in
        [(400.0, 20.0, 5.0), (0.0, 50.0, 2.0), (300.0, 0.0, 10.0)]
    {
        let paste = Material {
            law: Law::Paste {
                yield_stress,
                viscosity,
            },
            ..Material::paste()
        };
        let mut p = Particle::new([0.0; 2], [0.0; 2], 0, paste.law);
        p.change = [0.0, rate, 0.0, 0.0];
        for _ in 0..4000 {
            paste.deform(&mut p, 0.25e-3);
        }
        let (found, expected) = (paste.stress(&p)[1], yield_stress + viscosity * rate);
        assert!(
            (found - expected).abs() < 0.03 * expected,
            "{found}, not {expected}"
        );
    }
}

/// Paste on a slope only moves if its weight pulls harder than the limit.
#[test]
fn paste_waits_until_it_is_pulled_hard_enough() {
    let way = |yield_stress: f32| {
        let mut world = Mpm::new(80, 14, 0.02);
        let law = Law::Paste {
            yield_stress,
            viscosity: 20.0,
        };
        let number = world.add_material(Material {
            law,
            ..Material::paste()
        });
        world.sticky = true;
        world.add_block(number, [0.0, 0.0], [1.6, 0.2]);
        world.gravity = tilted(0.15);
        let before = mean(&world, |p| p.place[0]);
        for _ in 0..40 {
            world.advance(1.0 / 60.0);
        }
        mean(&world, |p| p.place[0]) - before
    };
    // The pull at the bottom of the layer, in pascals.
    let pull = 1000.0 * G * 0.15_f32.sin() * 0.2;
    let (still, flowing) = (way(1.2 * pull), way(0.4 * pull));
    assert!(
        still < 0.004 && flowing > 5.0 * still,
        "{still} and {flowing} m"
    );
}

#[test]
fn snow_remembers_being_pressed_and_pulled() {
    let snow = Material::snow();
    let squeeze = |rate: f32| {
        let mut p = Particle::new([0.0; 2], [0.0; 2], 0, snow.law);
        p.change = [rate, 0.0, 0.0, rate];
        for _ in 0..100 {
            snow.deform(&mut p, 0.001);
        }
        p
    };
    let (pressed, pulled) = (squeeze(-1.0), squeeze(1.0));
    assert!(pressed.memory < 0.9 && pulled.memory > 1.1);
    let push = |p: &Particle| snow.stress(p)[0].abs();
    assert!(push(&pressed) > 5.0 * push(&pulled));
}

#[test]
fn nothing_explodes_or_leaves_the_box() {
    let snow = |hardening| Material::solid(400.0, 100_000.0, 0.2, Law::Snow { hardening });
    let sand = |friction| Material::solid(1600.0, 300_000.0, 0.3, Law::Sand { friction });
    let paste = |yield_stress, viscosity| Material {
        law: Law::Paste {
            yield_stress,
            viscosity,
        },
        ..Material::paste()
    };
    let liquid = |viscosity| Material {
        law: Law::Liquid { viscosity },
        ..Material::water()
    };
    let jelly = |young| Material::solid(1000.0, young, 0.45, Law::Jelly);
    let all = [
        snow(0.0),
        snow(20.0),
        sand(0.02),
        sand(1.2),
        paste(0.0, 0.01),
        paste(0.0, 500.0),
        paste(5000.0, 1.0),
        liquid(0.0),
        liquid(100.0),
        jelly(2000.0),
        jelly(200_000.0),
    ];
    for material in all {
        let mut world = Mpm::new(24, 16, 0.05);
        let (a, b) = (
            world.add_material(material),
            world.add_material(Material::water()),
        );
        world.add_block(a, [0.1, 0.0], [0.5, 0.6]);
        world.add_ball(a, [0.9, 0.55], 0.12, [-6.0, -6.0]);
        world.add_block(b, [0.55, 0.0], [1.15, 0.15]);
        world.discs.push(Disc {
            center: [0.0, 0.2],
            radius: 0.15,
            speed: [6.0, 1.0],
        });
        for frame in 0..40 {
            // A hand that sweeps through everything, much faster than a person would.
            let t = frame as f32 / 60.0;
            world.discs[0].center = [(6.0 * t) % 1.2, 0.2 + t % 0.2];
            world.advance(1.0 / 60.0);
        }
        let [width, height] = world.size();
        for p in &world.particles {
            assert!(
                (0.0..=width).contains(&p.place[0]) && (0.0..=height).contains(&p.place[1]),
                "{material:?}: {p:?}"
            );
            assert!(
                p.speed[0].hypot(p.speed[1]) < 30.0 && p.shape.iter().all(|s| s.is_finite()),
                "{material:?}: {p:?}"
            );
        }
        // Without the hand, everything calms down.
        world.discs.clear();
        for _ in 0..120 {
            world.advance(1.0 / 60.0);
        }
        let calm = mean(&world, |p| p.speed[0].hypot(p.speed[1]));
        assert!(calm < 0.6, "{material:?} still moves with {calm}");
    }
}

#[test]
fn light_jelly_swims_and_heavy_jelly_sinks() {
    let height = |density: f32| {
        let mut world = Mpm::new(20, 15, 0.05);
        let water = world.add_material(Material::water());
        let jelly = world.add_material(Material::solid(density, 40_000.0, 0.3, Law::Jelly));
        world.add_block(water, [0.0, 0.0], [1.0, 0.3]);
        world.add_block(jelly, [0.4, 0.4], [0.6, 0.55]);
        for _ in 0..180 {
            world.advance(1.0 / 60.0);
        }
        let own: Vec<f32> = world
            .particles
            .iter()
            .filter(|p| p.material == jelly)
            .map(|p| p.place[1])
            .collect();
        own.iter().sum::<f32>() / own.len() as f32
    };
    assert!(height(400.0) > 0.27, "{}", height(400.0));
    assert!(height(2500.0) < 0.2, "{}", height(2500.0));
}
