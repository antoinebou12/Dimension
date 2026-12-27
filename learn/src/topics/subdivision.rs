//! Bindings of `algorithms::shapes::subdivision` for the page about subdivision surfaces.

use algorithms::shapes::subdivision::Mesh;
use wasm_bindgen::prelude::*;

/// Most rounds for a picture. Each one makes four times as many faces.
const MOST_ROUNDS: usize = 4;
/// From this round on, the light on neighbors goes over into each other if they are almost in
/// one plane. Before, the faces are so large that they should look flat.
const SMOOTH_LIGHT: usize = 3;
/// Cosine of the angle between two faces that still count as smooth, 30 degrees.
const ALMOST_FLAT: f64 = 0.866;

type Vector = [f64; 3];

fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sum(a: Vector, b: Vector) -> Vector {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The same direction with length 1, or zero.
fn unit(a: Vector) -> Vector {
    let length = dot(a, a).sqrt();
    a.map(|x| if length > 0.0 { x / length } else { 0.0 })
}

/// The same numbers for the graphics card.
fn small(a: &Vector) -> [f32; 3] {
    a.map(|x| x as f32)
}

/// A vector that stands on a face and is twice as long as the area of the face.
fn normal(points: &[Vector], face: &[u32]) -> Vector {
    let first = points[face[0] as usize];
    let away = |i: u32| [0, 1, 2].map(|k| points[i as usize][k] - first[k]);
    let mut out = [0.0; 3];
    for pair in face[1..].windows(2) {
        let [a, b] = [away(pair[0]), away(pair[1])];
        let cross = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        out = sum(out, cross);
    }
    out
}

/// A coarse shape with corners to drag, and the smooth shape that comes from it.
#[wasm_bindgen]
pub struct SubdivisionCage {
    cage: Mesh,
    /// The axis along which the outline of the shape was moved to make it solid.
    axis: usize,
    fine: Mesh,
    rounds: usize,
}

#[wasm_bindgen]
impl SubdivisionCage {
    /// `shape` is `cube`, `l`, `t`, `frame`, `tetrahedron` or `box`, which has no lid.
    #[wasm_bindgen(constructor)]
    pub fn new(shape: &str) -> Result<Self, String> {
        let cells = |cells: &[[i32; 2]]| {
            let cells: Vec<_> = cells.iter().map(|&[x, y]| [x, y, 0]).collect();
            Mesh::around_cubes(&cells)
        };
        let cage = match shape {
            "cube" => cells(&[[0, 0]]),
            "l" => cells(&[[0, 0], [1, 0], [0, 1], [0, 2]]),
            "t" => cells(&[[0, 2], [1, 2], [2, 2], [1, 1], [1, 0]]),
            "frame" => cells(&[
                [0, 0],
                [1, 0],
                [2, 0],
                [2, 1],
                [2, 2],
                [1, 2],
                [0, 2],
                [0, 1],
            ]),
            "tetrahedron" => Mesh::new(
                &[
                    [1.0, 1.0, 1.0],
                    [1.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0],
                    [0.0, 0.0, 1.0],
                ],
                &[[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]],
            ),
            "box" => {
                let whole = cells(&[[0, 0]]).map_err(|e| e.to_string())?;
                let top =
                    |face: &&[u32]| face.iter().all(|&i| whole.points()[i as usize][1] == 1.0);
                let rest: Vec<_> = whole.faces().filter(|face| !top(face)).collect();
                Mesh::new(whole.points(), &rest)
            }
            _ => return Err(format!("unknown shape {shape}")),
        };
        let mut cage = cage.map_err(|e| e.to_string())?;
        // Into the middle of the picture, and as large as it allows.
        let range = |k: usize| {
            let all = cage.points().iter().map(|p| p[k]);
            all.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), x| {
                (low.min(x), high.max(x))
            })
        };
        let ranges = [0, 1, 2].map(range);
        let sides = ranges.map(|(low, high)| high - low);
        let scale = (2.0 / sides[1]).min(2.9 / dot(sides, sides).sqrt());
        for point in cage.points_mut() {
            *point = [0, 1, 2].map(|k| scale * (point[k] - 0.5 * (ranges[k].0 + ranges[k].1)));
        }
        Ok(Self {
            fine: cage.clone(),
            axis: if shape == "box" { 1 } else { 2 },
            cage,
            rounds: 0,
        })
    }

    /// The corners of the coarse shape as x, y and z.
    pub fn points(&self) -> Vec<f64> {
        self.cage.points().as_flattened().to_vec()
    }

    /// The direction in which each corner of the coarse shape points.
    pub fn directions(&self) -> Vec<f64> {
        let mut out = vec![[0.0; 3]; self.cage.points().len()];
        for face in self.cage.faces() {
            let normal = unit(normal(self.cage.points(), face));
            for &i in face {
                out[i as usize] = sum(out[i as usize], normal);
            }
        }
        out.into_iter().flat_map(unit).collect()
    }

    /// The two ends of each edge of the coarse shape.
    pub fn edges(&self) -> Vec<u32> {
        self.cage
            .edges()
            .iter()
            .flat_map(|edge| edge.ends)
            .collect()
    }

    /// For how many rounds each edge stays sharp.
    pub fn sharpness(&self) -> Vec<f64> {
        self.cage
            .edges()
            .iter()
            .map(|edge| edge.sharpness)
            .collect()
    }

    /// Moves a corner.
    #[wasm_bindgen(js_name = movePoint)]
    pub fn move_point(&mut self, point: usize, x: f64, y: f64, z: f64) -> Result<(), String> {
        let place = self.cage.points_mut().get_mut(point);
        let place = place.ok_or("there is no such corner")?;
        if ![x, y, z].iter().all(|v| v.abs() < 1e6) {
            return Err("the place must be a number".into());
        }
        *place = [x, y, z];
        Ok(())
    }

    /// Changes how sharp an edge is. It can be infinite.
    pub fn sharpen(&mut self, edge: usize, sharpness: f64) -> Result<(), String> {
        if sharpness.is_nan() || sharpness < 0.0 {
            return Err("the sharpness must be zero or more".into());
        }
        let (_, value) = self
            .cage
            .sharpness_mut()
            .nth(edge)
            .ok_or("there is no such edge")?;
        *value = sharpness;
        Ok(())
    }

    /// Edges where the shape bends. `all` takes every such edge, and otherwise only the ones in
    /// the outline of the front and the back.
    pub fn bends(&self, all: bool) -> Vec<u32> {
        let mut normals = vec![Vec::new(); self.cage.edges().len()];
        for face in self.cage.faces() {
            let normal = unit(normal(self.cage.points(), face));
            for (k, &a) in face.iter().enumerate() {
                let b = face[(k + 1) % face.len()];
                let same = |edge: &[u32; 2]| *edge == [a, b] || *edge == [b, a];
                let edge = self.cage.edges().iter().position(|edge| same(&edge.ends));
                normals[edge.expect("each side has an edge")].push(normal);
            }
        }
        let bent = |edge: usize| match *normals[edge] {
            [a, b] => dot(a, b) < 0.99,
            _ => false,
        };
        let depth = |i: u32| self.cage.points()[i as usize][self.axis];
        let across = |edge: usize| {
            let [a, b] = self.cage.edges()[edge].ends;
            (depth(a) - depth(b)).abs() > 1e-9
        };
        let edges = 0..self.cage.edges().len();
        let chosen = edges.filter(|&edge| bent(edge) && (all || !across(edge)));
        chosen.map(|edge| edge as u32).collect()
    }

    /// Does some rounds, from the coarse shape on.
    pub fn refine(&mut self, rounds: usize) {
        self.rounds = rounds.min(MOST_ROUNDS);
        self.fine = (0..self.rounds).fold(self.cage.clone(), |mesh, _| mesh.round());
    }

    /// Number of points, edges and faces after the rounds, and of points inside where another
    /// number of edges than four meets.
    pub fn counts(&self) -> Vec<u32> {
        let mesh = &self.fine;
        let mut faces_at = vec![0; mesh.points().len()];
        for &i in mesh.faces().flatten() {
            faces_at[i as usize] += 1;
        }
        let edges_at = mesh.edges_at_points();
        let special = edges_at.iter().zip(&faces_at);
        // On the border, a point has one more edge than faces.
        let special = special.filter(|&(&edges, &faces)| edges == faces && edges != 4);
        let all = [
            mesh.points().len(),
            mesh.edges().len(),
            mesh.faces().count(),
            special.count(),
        ];
        all.map(|n| n as u32).to_vec()
    }

    /// Where a corner ends after infinitely many rounds.
    pub fn limit(&self, point: usize) -> Result<Vec<f64>, String> {
        if point >= self.cage.points().len() {
            return Err("there is no such corner".into());
        }
        Ok(self.cage.limit_point(point).to_vec())
    }

    /// The corners of all faces after the rounds, face by face.
    pub fn positions(&self) -> Vec<f32> {
        let points: Vec<_> = self.fine.points().iter().map(small).collect();
        let mut out = Vec::with_capacity(12 * self.fine.faces().count());
        for &i in self.fine.faces().flatten() {
            out.extend_from_slice(&points[i as usize]);
        }
        out
    }

    /// The direction of the surface at each of these corners.
    pub fn normals(&self) -> Vec<f32> {
        let mesh = &self.fine;
        let normals: Vec<_> = mesh
            .faces()
            .map(|face| normal(mesh.points(), face))
            .collect();
        let units: Vec<_> = normals.iter().map(|&n| unit(n)).collect();
        let mut out = Vec::with_capacity(12 * units.len());
        if self.rounds < SMOOTH_LIGHT {
            for (face, own) in mesh.faces().zip(&units) {
                for _ in face {
                    out.extend_from_slice(&small(own));
                }
            }
            return out;
        }
        // The faces at each point, one point after the other. `starts` first counts them, then says
        // where the ones of a point end, and at last where they start.
        let mut starts = vec![0; mesh.points().len() + 1];
        for &i in mesh.faces().flatten() {
            starts[i as usize] += 1;
        }
        let mut total = 0;
        for start in &mut starts {
            total += *start;
            *start = total;
        }
        let mut around = vec![0; total];
        for (number, face) in mesh.faces().enumerate() {
            for &i in face {
                starts[i as usize] -= 1;
                around[starts[i as usize]] = number;
            }
        }
        for (face, own) in mesh.faces().zip(&units) {
            for &i in face {
                let near = &around[starts[i as usize]..starts[i as usize + 1]];
                let mut mean = [0.0; 3];
                for &n in near {
                    if dot(units[n], *own) > ALMOST_FLAT {
                        mean = sum(mean, normals[n]);
                    }
                }
                out.extend_from_slice(&small(&unit(mean)));
            }
        }
        out
    }

    /// Triangles between the corners of [`positions`](Self::positions).
    pub fn triangles(&self) -> Vec<u32> {
        let mut out = Vec::new();
        let mut first = 0;
        for face in self.fine.faces() {
            let count = face.len() as u32;
            out.extend((1..count - 1).flat_map(|k| [first, first + k, first + k + 1]));
            first += count;
        }
        out
    }

    /// A strip of two triangles for each edge after the rounds, as `Surface` in `surface.js` draws
    /// it: six times both ends of the edge, and which corner of the strip this is.
    pub fn strips(&self) -> Vec<f32> {
        const CORNERS: [[f32; 2]; 6] = [
            [0.0, -1.0],
            [1.0, -1.0],
            [1.0, 1.0],
            [0.0, -1.0],
            [1.0, 1.0],
            [0.0, 1.0],
        ];
        let mut out = Vec::with_capacity(48 * self.fine.edges().len());
        for edge in self.fine.edges() {
            let [a, b] = edge.ends.map(|i| small(&self.fine.points()[i as usize]));
            for corner in CORNERS {
                out.extend_from_slice(&a);
                out.extend_from_slice(&b);
                out.extend_from_slice(&corner);
            }
        }
        out
    }
}

/// Faces of the flat mesh for the picture of one round. Inside, there are points with three, four
/// and five edges.
const SHEET: [&[u32]; 8] = [
    &[0, 1, 4, 3],
    &[1, 2, 5, 4],
    &[3, 4, 7, 6],
    &[4, 5, 8, 7],
    &[2, 9, 10, 5],
    &[5, 10, 11],
    &[5, 11, 12, 8],
    &[10, 13, 14, 12, 11],
];

/// One round in a flat mesh, with the weights of each new point.
#[wasm_bindgen]
pub struct SubdivisionRound {
    mesh: Mesh,
    next: Mesh,
}

#[wasm_bindgen]
impl SubdivisionRound {
    /// Takes x and y of 15 points.
    #[wasm_bindgen(constructor)]
    pub fn new(points: &[f64]) -> Result<Self, String> {
        let (pairs, rest) = points.as_chunks();
        if pairs.len() != 15 || !rest.is_empty() || !points.iter().all(|x| x.abs() < 1e6) {
            return Err("the mesh has 15 points with x and y".into());
        }
        let points: Vec<_> = pairs.iter().map(|&[x, y]| [x, y, 0.0]).collect();
        let mesh = Mesh::new(&points, &SHEET).map_err(|e| e.to_string())?;
        let next = mesh.round();
        Ok(Self { mesh, next })
    }

    /// The ends of all edges of the mesh.
    pub fn edges(&self) -> Vec<u32> {
        self.mesh
            .edges()
            .iter()
            .flat_map(|edge| edge.ends)
            .collect()
    }

    /// Each face of the mesh as its number of corners, and then the corners.
    pub fn faces(&self) -> Vec<u32> {
        let faces = self.mesh.faces();
        faces
            .flat_map(|face| [&[face.len() as u32], face].concat())
            .collect()
    }

    /// x and y of all points after the round: first the old points, then one for each face, and
    /// then one for each edge.
    #[wasm_bindgen(js_name = newPoints)]
    pub fn new_points(&self) -> Vec<f64> {
        self.next
            .points()
            .iter()
            .flat_map(|&[x, y, _]| [x, y])
            .collect()
    }

    /// The four corners of each face after the round.
    #[wasm_bindgen(js_name = newFaces)]
    pub fn new_faces(&self) -> Vec<u32> {
        self.next.faces().flatten().copied().collect()
    }

    /// How much of each old point is in a new one.
    pub fn weights(&self, point: usize) -> Result<Vec<f64>, String> {
        if point >= self.next.points().len() {
            return Err("there is no such point".into());
        }
        Ok(self.mesh.weights(point))
    }

    /// x and y of both ends of each edge after more rounds.
    pub fn later(&self, rounds: usize) -> Vec<f64> {
        let mesh = (0..rounds.min(MOST_ROUNDS)).fold(self.mesh.clone(), |mesh, _| mesh.round());
        let ends = mesh.edges().iter().flat_map(|edge| edge.ends);
        let place = |i: u32| mesh.points()[i as usize];
        ends.map(place).flat_map(|[x, y, _]| [x, y]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_shapes_can_be_drawn_after_every_round() {
        for (shape, holes) in [
            ("cube", 0),
            ("l", 0),
            ("t", 0),
            ("frame", 1),
            ("tetrahedron", 0),
            ("box", 0),
        ] {
            let mut cage = SubdivisionCage::new(shape).unwrap();
            for all in [true, false] {
                for edge in cage.bends(all) {
                    cage.sharpen(edge as usize, 1.5).unwrap();
                }
            }
            for rounds in 0..4 {
                cage.refine(rounds);
                let [points, edges, faces, special] = cage.counts()[..] else {
                    panic!("four numbers");
                };
                let sides = i64::from(points) - i64::from(edges) + i64::from(faces);
                // The box has no lid, so it is a sheet with a border.
                let sheet = i64::from(shape == "box");
                assert_eq!(sides, 2 - 2 * holes - sheet, "{shape}");
                assert!(special <= 26, "{shape} {special}");
                let (positions, normals) = (cage.positions(), cage.normals());
                assert_eq!(positions.len(), normals.len());
                let (normals, []) = normals.as_chunks::<3>() else {
                    panic!()
                };
                assert!(
                    normals
                        .iter()
                        .all(|[x, y, z]| ((x * x + y * y + z * z) - 1.0).abs() < 1e-3)
                );
                let corners = positions.len() as u32 / 3;
                assert!(cage.triangles().iter().all(|&i| i < corners));
                assert_eq!(cage.strips().len(), 48 * edges as usize);
            }
        }
    }

    #[test]
    fn sharp_edges_everywhere_keep_the_shape() {
        let mut cage = SubdivisionCage::new("l").unwrap();
        for edge in cage.bends(true) {
            cage.sharpen(edge as usize, f64::INFINITY).unwrap();
        }
        cage.refine(3);
        let (points, limit) = (cage.points(), cage.limit(3).unwrap());
        assert_eq!(limit, points[9..12]);
        // Two outlines with 10 edges each. Their edges in the middle of a straight side count too.
        assert_eq!(cage.bends(false).len(), 20);
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(SubdivisionCage::new("moon").is_err());
        let mut cage = SubdivisionCage::new("cube").unwrap();
        assert!(cage.move_point(8, 0.0, 0.0, 0.0).is_err());
        assert!(cage.move_point(0, f64::NAN, 0.0, 0.0).is_err());
        assert!(cage.sharpen(12, 1.0).is_err());
        assert!(cage.sharpen(0, f64::NAN).is_err());
        assert!(cage.limit(8).is_err());
        assert!(SubdivisionRound::new(&[0.0; 10]).is_err());
        let round = SubdivisionRound::new(&[0.0; 30]).unwrap();
        assert!(round.weights(45).is_err());
    }
}
