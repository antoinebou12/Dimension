//! Where lamps look from. The sun has two tiles in the atlas: one around the target of the eye and one
//! around the whole scene. Tiles 2 and 3 belong to spots.

use super::lens::Lens;
use super::math::{add, dot, frame, length, scale, sub, unit_or, Bounds, Vec3};
use super::types::{Eye, Light, LightKind};

pub(super) const TILES: usize = 4;
const SIDE: u32 = 2048;

pub(super) struct Tile {
    pub lens: Lens,
    /// Corner and side in the atlas in texels.
    pub corner: [u32; 2],
    pub side: u32,
    /// Size of a texel in the world, at distance 1 for spots.
    pub texel: f32,
}

#[derive(Default)]
pub(super) struct ShadowPlan {
    pub tiles: [Option<Tile>; TILES],
    /// Side of the largest tile.
    pub side: u32,
    pub atlas: [u32; 2],
    /// First tile of each light, or -1.
    pub of_light: Vec<i32>,
    /// The first two tiles belong to the strongest lamp of the sky.
    pub of_sky: bool,
}

impl ShadowPlan {
    /// Without a sun, `key` is the direction to a lamp in the sky that takes its place.
    pub fn new(
        lights: &[Light],
        key: Option<Vec3>,
        lens: &Lens,
        scene: Bounds,
        casters: Bounds,
        max_side: u32,
    ) -> Self {
        let casts = |light: &&Light| {
            light.casts_shadow && light.intensity > 0.0 && light.kind != LightKind::Point
        };
        let full = SIDE.min(max_side / 2);
        let mut plan = Self {
            side: if lights.iter().any(|l| casts(&l)) {
                full
            } else {
                full / 2
            },
            of_light: vec![-1; lights.len()],
            ..Self::default()
        };
        if casters.is_empty() {
            return plan;
        }
        let mut spots = 2..TILES;
        for (light, first) in lights.iter().zip(0..) {
            if !casts(&light) {
                continue;
            }
            let tile = match light.kind {
                LightKind::Sun if plan.tiles[1].is_none() => {
                    plan.put_sun(light.direction, lens, scene, casters, full);
                    0
                }
                LightKind::Spot { outer, .. } => {
                    let Some(tile) = spots.next() else {
                        continue;
                    };
                    plan.put(tile, Some(spot_view(light, outer, scene, full)), full);
                    tile
                }
                _ => continue,
            };
            plan.of_light[first] = tile as i32;
        }
        if let (Some(toward), None) = (key, &plan.tiles[1]) {
            // Soft shadows need fewer texels.
            plan.put_sun(scale(toward, -1.0), lens, scene, casters, full / 2);
            plan.of_sky = true;
        }
        let used = plan.tiles.iter().flatten().count() as u32;
        plan.atlas = [used.min(2) * plan.side, used.div_ceil(2) * plan.side];
        plan
    }

    fn put_sun(&mut self, direction: Vec3, lens: &Lens, scene: Bounds, casters: Bounds, side: u32) {
        let [near, far] = sun_views(direction, lens, scene, casters, side);
        self.put(0, near, side);
        self.put(1, far, side);
    }

    fn put(&mut self, index: usize, view: Option<(Lens, f32)>, side: u32) {
        let slot = self.tiles.iter().flatten().count() as u32;
        self.tiles[index] = view.map(|(lens, texel)| Tile {
            lens,
            corner: [slot % 2 * self.side, slot / 2 * self.side],
            side,
            texel,
        });
    }

    /// Offset and size of a tile in the coordinates of the atlas.
    pub fn area(&self, tile: &Tile) -> [f32; 4] {
        let [width, height] = self.atlas.map(|v| v as f32);
        [
            tile.corner[0] as f32 / width,
            tile.corner[1] as f32 / height,
            tile.side as f32 / width,
            tile.side as f32 / height,
        ]
    }
}

/// The radius grows in steps, so that a small change of the scene does not move all texels.
fn stepped(radius: f32) -> f32 {
    ((radius.max(1e-3).log2() * 2.0).ceil() * 0.5).exp2()
}

fn sun_views(
    direction: Vec3,
    lens: &Lens,
    scene: Bounds,
    casters: Bounds,
    side: u32,
) -> [Option<(Lens, f32)>; 2] {
    let forward = unit_or(direction, [0.0, -1.0, 0.0]);
    let (right, up) = frame(forward, [0.0, 1.0, 0.0]);
    let whole = scene.with(casters);
    let reach = whole.radius() * 1.01 + 0.01;
    let start = dot(whole.center(), forward) - reach;
    let view = |center: Vec3, radius: f32| {
        let texel = 2.0 * radius / side as f32;
        let snapped = |axis: Vec3| (dot(center, axis) / texel).round() * texel;
        let position = add(
            add(scale(right, snapped(right)), scale(up, snapped(up))),
            scale(forward, start),
        );
        let eye = Eye {
            position,
            target: add(position, forward),
            up,
            height: 2.0 * radius,
            orthographic: true,
            near: 0.0,
            far: 2.0 * reach,
        };
        Some((Lens::new(&eye, side as f32, side as f32), texel))
    };
    let far_radius = stepped(casters.radius() * 1.02);
    let wide = lens.half[0].max(lens.half[1]);
    let seen = if lens.orthographic {
        wide
    } else {
        wide * lens.focus
    };
    let near_radius = stepped(1.4 * seen);
    let focus = add(lens.position, scale(lens.forward, lens.focus));
    [
        (near_radius < 0.6 * far_radius)
            .then(|| view(focus, near_radius))
            .flatten(),
        view(casters.center(), far_radius),
    ]
}

fn spot_view(light: &Light, outer: f32, scene: Bounds, side: u32) -> (Lens, f32) {
    let direction = unit_or(light.direction, [0.0, -1.0, 0.0]);
    let (_, up) = frame(direction, [0.0, 1.0, 0.0]);
    let far = if light.range > 0.0 {
        light.range
    } else {
        length(sub(scene.center(), light.position)) + scene.radius() + 0.1
    };
    let eye = Eye {
        position: light.position,
        target: add(light.position, direction),
        up,
        height: (2.05 * outer).clamp(0.02, 2.9),
        orthographic: false,
        near: (0.01 * far).min(0.05),
        far,
    };
    let lens = Lens::new(&eye, side as f32, side as f32);
    let texel = 2.0 * lens.half[1] / side as f32;
    (lens, texel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moving_eye_does_not_move_the_shadow_of_the_scene() {
        let sun = Light {
            id: 1,
            kind: LightKind::Sun,
            position: [0.0; 3],
            direction: [0.3, -0.9, 0.2],
            color: [1.0; 3],
            intensity: 3.0,
            range: 0.0,
            casts_shadow: true,
        };
        let scene = Bounds {
            min: [-20.0, 0.0, -20.0],
            max: [20.0, 3.0, 20.0],
        };
        let matrices = |angle: f32| {
            let eye = Eye {
                position: [4.0 * angle.sin(), 2.0, 4.0 * angle.cos()],
                target: [0.0; 3],
                up: [0.0, 1.0, 0.0],
                height: 0.8,
                orthographic: false,
                near: 0.1,
                far: 100.0,
            };
            let lens = Lens::new(&eye, 800.0, 600.0);
            let plan = ShadowPlan::new(&[sun], None, &lens, scene, scene, 8192);
            assert_eq!(plan.atlas, [2 * SIDE, SIDE]);
            plan.tiles.map(|t| t.map(|t| t.lens.view_projection))
        };
        assert_eq!(matrices(0.3), matrices(2.1));
    }
}
