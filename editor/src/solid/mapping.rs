//! What a robot with SLAM knows: its map, and where it thinks it is.

use super::document::{Against, Kind};
use super::sensors::{CAMERA_NOISE, Eye};
use super::shape::Key;
use crate::viewport::math::{Vec3, cross, dot, sub};
use algorithms::robots::slam::practice::feel;
use algorithms::robots::slam::{Method, Pose2, Settings, Slam};
use algorithms::statistic::Pcg32;
use parse::json::ToJson;
use render::studio::{MeshData, MeshVertex};
use std::sync::Arc;

/// Way between two points of a drawn way, in meters, and the most points that are kept.
const STRIDE: f32 = 0.12;
const MOST: usize = 2000;
/// Log odds above which a cell is drawn as a wall.
const WALL: f32 = 0.8;
/// Height of the walls in the drawn map, in meters.
const KERB: f32 = 0.1;

/// Copies share everything until one of them changes.
#[derive(Clone, Debug)]
pub struct Mind {
    pub id: u32,
    /// The sensor that it uses.
    pub eye: u32,
    pub settings: Settings,
    pub known: Option<Arc<Known>>,
}

#[derive(Clone, Debug)]
pub struct Known {
    slam: Slam,
    truth: Pose2,
    wheels: Pose2,
    random: Pcg32,
    /// Where it was, and where it was according to its wheels.
    ways: [Vec<[f32; 2]>; 2],
    recognized: u32,
    version: u32,
    /// Height of the floor below the robot.
    pub floor: f32,
}

/// Numbers about one robot that draws a map.
#[derive(Clone, Debug, Default, PartialEq, ToJson)]
pub struct MapReport {
    /// The SLAM object, the robot and the sensor.
    pub id: u32,
    pub robot: Option<u32>,
    pub sensor: u32,
    pub name: String,
    /// Distance between the guess and the truth, in meters, and that of the wheels alone.
    pub error: f32,
    pub wheel_error: f32,
    pub key_frames: usize,
    /// Links that close a loop, and how often it recognized a place.
    pub loops: usize,
    pub recognized: u32,
    /// Share of the last scan that lies on known walls.
    pub fit: f32,
    /// Grows with each change of the map.
    pub version: u32,
    /// Smallest X and largest Z of the map, and the side of a cell.
    pub corner: [f32; 2],
    pub cell: f32,
    /// Cells per row, and rows.
    pub size: [usize; 2],
    /// X, Z and direction of the truth, of what the wheels say, and of the guess.
    pub places: [[f32; 3]; 3],
}

pub fn settings(slam: &Kind, sensor: &Kind) -> Settings {
    let usual = Settings::default();
    let Kind::Slam {
        method,
        cell,
        key_distance,
        loop_radius,
        ..
    } = slam
    else {
        return usual;
    };
    let noise = match sensor {
        Kind::Lidar { noise, .. } => *noise,
        _ => CAMERA_NOISE,
    };
    Settings {
        cell: f64::from(*cell),
        noise: f64::from(noise.max(0.005)),
        slip: 0.12,
        key_distance: f64::from(*key_distance),
        loop_radius: f64::from(*loop_radius),
        method: match method {
            Against::Wheels => Method::Wheels,
            Against::Matching => Method::Matching,
            Against::Loops => Method::Loops,
        },
        ..usual
    }
}

impl Mind {
    /// Takes in a new scan. `error` is that of the wheels.
    pub fn think(&mut self, eye: &Eye, error: f32, floor: f32) {
        let Some(known) = &mut self.known else {
            let mut slam = Slam::new(self.settings, eye.place);
            slam.step(Pose2::default(), &eye.beams);
            self.known = Some(Arc::new(Known {
                slam,
                truth: eye.place,
                wheels: eye.place,
                random: Pcg32::new(u64::from(self.id) + 5),
                ways: Default::default(),
                recognized: 0,
                version: 1,
                floor,
            }));
            return;
        };
        let known = Arc::make_mut(known);
        let motion = known.truth.to(&eye.place);
        // Who stands still learns nothing new.
        if motion.length() < 1e-4 && motion.angle.abs() < 1e-4 {
            return;
        }
        let felt = feel(&motion, f64::from(error), &mut known.random);
        known.truth = eye.place;
        known.wheels = known.wheels.then(&felt);
        let progress = known.slam.step(felt, &eye.beams);
        known.recognized += u32::from(progress.recognized.is_some());
        known.version += u32::from(progress.key_frame || progress.corrected > 0.0);
        for (way, pose) in known.ways.iter_mut().zip([known.truth, known.wheels]) {
            let [x, z, _] = seen(&pose);
            let far = |last: &[f32; 2]| (last[0] - x).hypot(last[1] - z) > STRIDE;
            if way.last().is_none_or(far) {
                way.push([x, z]);
            }
            if way.len() > MOST {
                way.drain(..MOST / 4);
            }
        }
    }

    pub fn report(&self) -> Option<MapReport> {
        let known = self.known.as_ref()?;
        let (slam, map) = (&known.slam, known.slam.map());
        let [x, y] = map.corner();
        let away = |pose: &Pose2| known.truth.to(pose).length() as f32;
        Some(MapReport {
            id: self.id,
            sensor: self.eye,
            error: away(&slam.pose()),
            wheel_error: away(&known.wheels),
            key_frames: slam.graph().poses.len(),
            loops: slam.graph().links.iter().filter(|l| l.closes).count(),
            recognized: known.recognized,
            fit: slam.fit() as f32,
            version: known.version,
            corner: [x as f32, -y as f32],
            cell: map.cell() as f32,
            size: map.size(),
            places: [known.truth, known.wheels, slam.pose()].map(|p| seen(&p)),
            ..MapReport::default()
        })
    }

    pub fn bytes(&self) -> usize {
        let ways = |known: &Arc<Known>| {
            let points: usize = known.ways.iter().map(Vec::len).sum();
            let graph = known.slam.graph();
            // The map is copied only with a key frame, and those come with every tenth scan or so.
            let map = known.slam.map().odds().len() * 8 / 10;
            8 * points + 24 * graph.poses.len() + 130 * graph.links.len() + map
        };
        self.known.as_ref().map_or(0, ways)
    }
}

/// X, Z and direction.
fn seen(pose: &Pose2) -> [f32; 3] {
    [pose.x as f32, -pose.y as f32, pose.angle as f32]
}

impl Known {
    /// The map from above, as a picture: free is light, walls are dark, and the unknown is clear.
    pub fn picture(&self) -> Vec<u8> {
        let map = self.slam.map();
        let [width, _] = map.size();
        let rows = map.odds().chunks(width.max(1)).rev();
        let paint = |odds: &f32| {
            let chance = 1.0 / (1.0 + (-odds).exp());
            let light = 235.0 - 215.0 * chance;
            let sure = (odds.abs() * 1.6).min(1.0);
            let [r, g, b] = [1.0, 1.02, 1.08].map(|tint| (light * tint).min(255.0) as u8);
            [r, g, b, (235.0 * sure) as u8]
        };
        rows.flatten().flat_map(paint).collect()
    }

    /// Lines on the floor as X and Z of both ends, and what they are: 0 the true way, 1 the way of the
    /// wheels, 2 a link of the graph, 3 a link that closes a loop.
    pub fn lines(&self) -> Vec<[f32; 5]> {
        let ways = self.ways.iter().zip([0.0, 1.0]).flat_map(|(way, kind)| {
            let pairs = way.windows(2);
            pairs.map(move |w| [w[0][0], w[0][1], w[1][0], w[1][1], kind])
        });
        let graph = self.slam.graph();
        let links = graph.links.iter().map(|link| {
            let [a, b] = [link.from, link.to].map(|i| seen(&graph.poses[i]));
            [a[0], a[1], b[0], b[1], if link.closes { 3.0 } else { 2.0 }]
        });
        ways.chain(links).collect()
    }

    /// Another number for each other map.
    pub fn key(&self) -> u64 {
        let mut key = Key::new();
        key.text("map");
        key.number(self.slam.map().cell() as f32);
        key.number(self.floor);
        for pose in &self.slam.graph().poses {
            seen(pose).iter().for_each(|v| key.number(*v));
        }
        key.done()
    }

    /// Low walls where the robot has seen some.
    pub fn walls(&self) -> MeshData {
        let map = self.slam.map();
        let ([width, height], cell) = (map.size(), map.cell() as f32);
        let corner = map.corner().map(|v| v as f32);
        let stands =
            |x: usize, y: usize| x < width && y < height && map.odds()[y * width + x] > WALL;
        let mut mesh = MeshData::default();
        for y in 0..height {
            for x in (0..width).filter(|x| stands(*x, y)) {
                let [low, high] = [0.0, 1.0].map(|k| {
                    let along = corner[0] + (x as f32 + k) * cell;
                    let across = -(corner[1] + (y as f32 + k) * cell);
                    [along, self.floor + 0.005 + k * KERB, across]
                });
                let at = |i: [usize; 3]| -> Vec3 {
                    [0, 1, 2].map(|k| if i[k] == 0 { low[k] } else { high[k] })
                };
                let mut face = |normal: Vec3, tangent: Vec3, corners: [[usize; 3]; 4]| {
                    quad(&mut mesh, normal, tangent, corners.map(at));
                };
                let (long, deep) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
                face(
                    [0.0, 1.0, 0.0],
                    long,
                    [[0, 1, 0], [1, 1, 0], [1, 1, 1], [0, 1, 1]],
                );
                if !stands(x + 1, y) {
                    face(long, deep, [[1, 0, 0], [1, 0, 1], [1, 1, 1], [1, 1, 0]]);
                }
                if x == 0 || !stands(x - 1, y) {
                    face(
                        [-1.0, 0.0, 0.0],
                        deep,
                        [[0, 0, 1], [0, 0, 0], [0, 1, 0], [0, 1, 1]],
                    );
                }
                if !stands(x, y + 1) {
                    face(
                        [0.0, 0.0, -1.0],
                        long,
                        [[1, 0, 1], [0, 0, 1], [0, 1, 1], [1, 1, 1]],
                    );
                }
                if y == 0 || !stands(x, y - 1) {
                    face(deep, long, [[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0]]);
                }
            }
        }
        mesh
    }
}

fn quad(mesh: &mut MeshData, normal: Vec3, tangent: Vec3, corners: [Vec3; 4]) {
    let first = mesh.vertices.len() as u32;
    let [x, y, z] = tangent;
    mesh.vertices.extend(corners.map(|position| MeshVertex {
        position,
        normal,
        tangent: [x, y, z, 1.0],
        uv: [0.0; 2],
        color: [1.0; 4],
    }));
    let [a, b, c, _] = corners;
    let faces = dot(cross(sub(b, a), sub(c, a)), normal) > 0.0;
    let order = if faces {
        [0, 1, 2, 0, 2, 3]
    } else {
        [0, 2, 1, 0, 3, 2]
    };
    mesh.indices.extend(order.map(|i| first + i));
}
