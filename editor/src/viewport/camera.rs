//! The camera: it orbits a point in 3D, and slides over the plane in 2D.

use super::math::{Vec3, add, cross, length, meet, mix, scale, sub};
use render::studio::{Eye, Lens};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const MOVE_MS: f32 = 320.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    target: Vec3,
    yaw: f32,
    pitch: f32,
    distance: f32,
}

impl Pose {
    fn mix(self, to: Self, t: f32) -> Self {
        let turn = (to.yaw - self.yaw + PI).rem_euclid(TAU) - PI;
        Self {
            target: mix(self.target, to.target, t),
            yaw: self.yaw + turn * t,
            pitch: self.pitch + (to.pitch - self.pitch) * t,
            distance: self.distance * (to.distance / self.distance).powf(t),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Camera {
    flat: bool,
    pose: Pose,
    /// Where it comes from, where it goes, and the time since the start.
    travel: Option<(Pose, Pose, f32)>,
    pub orthographic: bool,
    /// Height of the picture in radians.
    pub angle: f32,
    size: [f32; 2],
}

impl Camera {
    pub fn new(flat: bool) -> Self {
        let mut camera = Self {
            flat,
            pose: Pose {
                target: [0.0; 3],
                yaw: 0.0,
                pitch: 0.0,
                distance: 12.0,
            },
            travel: None,
            orthographic: flat,
            angle: 0.75,
            size: [1280.0, 720.0],
        };
        camera.home(None);
        camera.travel = None;
        camera.pose = camera.home_pose(None);
        camera
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        self.size = [width.max(1.0), height.max(1.0)];
    }

    pub fn eye(&self) -> Eye {
        let Pose {
            target,
            yaw,
            pitch,
            distance,
        } = self.pose;
        let (sin, cos) = pitch.sin_cos();
        let forward = [-yaw.sin() * cos, -sin, -yaw.cos() * cos];
        let up = cross([yaw.cos(), 0.0, -yaw.sin()], forward);
        if self.orthographic {
            // Far enough away that nothing is behind the eye.
            let back = if self.flat {
                100.0
            } else {
                200.0 + distance * 4.0
            };
            Eye {
                position: sub(target, scale(forward, back)),
                target,
                up,
                height: 2.0 * distance * (0.5 * self.angle).tan(),
                orthographic: true,
                near: 0.1,
                far: 2.0 * back,
            }
        } else {
            Eye {
                position: sub(target, scale(forward, distance)),
                target,
                up,
                height: self.angle,
                orthographic: false,
                near: (distance * 0.004).clamp(0.002, 0.5),
                far: (distance * 100.0).clamp(500.0, 20_000.0),
            }
        }
    }

    pub fn lens(&self) -> Lens {
        Lens::new(&self.eye(), self.size[0], self.size[1])
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        if self.flat {
            return self.pan(dx, dy);
        }
        self.travel = None;
        self.pose.yaw = (self.pose.yaw - dx * 0.007).rem_euclid(TAU);
        self.pose.pitch = (self.pose.pitch + dy * 0.007).clamp(-FRAC_PI_2, FRAC_PI_2);
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.travel = None;
        let lens = self.lens();
        let pixel = lens.pixel_size(self.pose.target);
        let path = add(
            scale(lens.right(), -dx * pixel),
            scale(lens.up(), dy * pixel),
        );
        self.pose.target = add(self.pose.target, path);
    }

    /// Zooms so that the point under the pointer stays where it is.
    pub fn zoom(&mut self, delta: f32, x: f32, y: f32) {
        self.travel = None;
        let before = self.pose.distance;
        let factor = (delta * 0.0014).clamp(-1.0, 1.0).exp();
        let distance = (before * factor).clamp(0.05, 5_000.0);
        let lens = self.lens();
        if let Some(p) = meet(lens.ray(x, y), self.pose.target, lens.forward()) {
            self.pose.target = mix(p, self.pose.target, distance / before);
        }
        self.pose.distance = distance;
    }

    pub fn home(&mut self, bounds: Option<[Vec3; 2]>) {
        self.go(self.home_pose(bounds));
    }

    fn home_pose(&self, bounds: Option<[Vec3; 2]>) -> Pose {
        let start = if self.flat {
            [[0.0, 3.0, 0.0], [6.0, 3.0, 0.0]]
        } else {
            [[0.0, 0.8, 0.0], [3.0, 1.5, 3.0]]
        };
        let [center, half] = bounds.unwrap_or(start);
        Pose {
            yaw: if self.flat { 0.0 } else { 0.65 },
            pitch: if self.flat { 0.0 } else { 0.38 },
            ..self.around(center, half.map(|v| v.min(30.0)))
        }
    }

    /// Shows all of this from one direction.
    pub fn facing(size: [f32; 2], bounds: Option<[Vec3; 2]>, yaw: f32, pitch: f32) -> Eye {
        let mut camera = Self::new(false);
        camera.resize(size[0], size[1]);
        camera.pose = Pose {
            yaw,
            pitch,
            ..camera.home_pose(bounds)
        };
        camera.eye()
    }

    pub fn focus(&mut self, [center, half]: [Vec3; 2]) {
        self.go(self.around(center, half));
    }

    pub fn look_along(&mut self, yaw: f32, pitch: f32) {
        self.go(Pose {
            yaw,
            pitch,
            ..self.pose
        });
    }

    /// Shows at least what a camera with this height in radians sees.
    pub fn look_from(&mut self, at: Vec3, target: Vec3, fov: f32) {
        if let Some(pose) = self.pose_at(at, target, fov) {
            self.orthographic = false;
            self.go(pose);
        }
    }

    /// Like [`look_from`](Self::look_from), but at once.
    pub fn stand_at(&mut self, at: Vec3, target: Vec3, fov: f32) {
        if let Some(pose) = self.pose_at(at, target, fov) {
            (self.pose, self.travel) = (pose, None);
        }
    }

    fn pose_at(&self, at: Vec3, target: Vec3, fov: f32) -> Option<Pose> {
        let way = sub(target, at);
        let far = length(way);
        if far < 1e-3 {
            return None;
        }
        let zoom = (0.5 * fov).tan() / (0.5 * self.angle).tan();
        // Scenes are made for wide pictures.
        let narrow = (1.5 * self.size[1] / self.size[0]).clamp(1.0, 2.5);
        Some(Pose {
            target,
            yaw: (-way[0]).atan2(-way[2]).rem_euclid(TAU),
            pitch: (-way[1] / far).asin(),
            distance: far * zoom * narrow,
        })
    }

    pub fn is_flat(&self) -> bool {
        self.flat
    }

    /// Goes on with a move of the camera. True while there is one.
    pub fn tick(&mut self, ms: f32) -> bool {
        let Some((from, to, since)) = self.travel else {
            return false;
        };
        let t = ((since + ms) / MOVE_MS).clamp(0.0, 1.0);
        self.pose = from.mix(to, t * t * (3.0 - 2.0 * t));
        self.travel = (t < 1.0).then_some((from, to, since + ms));
        true
    }

    fn around(&self, center: Vec3, half: Vec3) -> Pose {
        let wide = (self.size[0] / self.size[1]).max(0.2);
        let tall = (0.5 * self.angle).tan();
        let distance = if self.flat {
            (half[1] / tall).max(half[0] / (tall * wide)) * 1.2
        } else {
            let narrow = tall.min(tall * wide).atan();
            length(half) / narrow.sin() * 1.05
        };
        Pose {
            target: center,
            distance: distance.clamp(0.3, 2_000.0),
            ..self.pose
        }
    }

    fn go(&mut self, to: Pose) {
        self.travel = Some((self.pose, to, 0.0));
    }
}
