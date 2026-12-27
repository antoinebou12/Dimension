//! Bindings of `algorithms::graphs::any_angle`.

use algorithms::graphs::any_angle::{Method, Search, Step, Walls};
use algorithms::more_statistic::random::Pcg32;
use wasm_bindgen::prelude::*;

/// Walls to draw, and the last search between them.
#[wasm_bindgen]
pub struct AngleMap {
    walls: Walls,
    search: Option<Search>,
}

#[wasm_bindgen]
impl AngleMap {
    /// Reads a map from a picture, in which `#` is a wall.
    #[wasm_bindgen(constructor)]
    pub fn new(picture: &str) -> Result<Self, String> {
        let width = picture.lines().next().map_or(0, str::len);
        if width == 0 || picture.lines().any(|line| line.len() != width) {
            return Err("all rows of the map must have the same length".to_string());
        }
        Ok(Self {
            walls: Walls::parse(picture),
            search: None,
        })
    }

    /// A large map: `open`, `rocks`, `dense` or `rooms`.
    pub fn large(kind: &str, size: usize, seed: u32) -> Result<Self, String> {
        const ROOM: usize = 20;
        if !(2 * ROOM..=400).contains(&size) {
            return Err("this size is not possible".to_string());
        }
        let mut random = Pcg32::new(u64::from(seed));
        let share = match kind {
            "open" => 1,
            "rocks" => 10,
            "dense" => 30,
            "rooms" => 0,
            _ => return Err(format!("no map is called {kind}")),
        };
        let cells = (0..size * size).map(|_| random.below(100) < share);
        let mut walls = Walls::new(size, cells.collect());
        if kind == "rooms" {
            for wall in (ROOM - 1..size - 1).step_by(ROOM) {
                for i in 0..size {
                    walls.set(wall, i, true);
                    walls.set(i, wall, true);
                }
            }
            // Each wall between two rooms gets a door.
            for wall in (ROOM - 1..size - 1).step_by(ROOM) {
                for room in (0..size - ROOM + 1).step_by(ROOM) {
                    let doors = [(); 2].map(|()| room + 2 + random.below(14) as usize);
                    for i in 0..2 {
                        walls.set(wall, doors[0] + i, false);
                        walls.set(doors[1] + i, wall, false);
                    }
                }
            }
        }
        Ok(Self {
            walls,
            search: None,
        })
    }

    #[wasm_bindgen(getter)]
    pub fn width(&self) -> usize {
        self.walls.width()
    }

    #[wasm_bindgen(getter)]
    pub fn height(&self) -> usize {
        self.walls.height()
    }

    /// 1 for each cell that is a wall, and 0 for the others.
    pub fn walls(&self) -> Vec<u8> {
        let (width, height) = (self.width() as i32, self.height() as i32);
        (0..width * height)
            .map(|i| u8::from(self.walls.is_wall(i % width, i / width)))
            .collect()
    }

    pub fn set(&mut self, x: usize, y: usize, wall: bool) {
        if x < self.width() && y < self.height() {
            self.walls.set(x, y, wall);
        }
    }

    /// Searches a way between two crossings of grid lines, each as column and row. `method` is
    /// `grid`, `theta`, `zeta` or `nested`.
    pub fn search(&mut self, start: &[i32], goal: &[i32], method: &str) -> Result<(), String> {
        let method = match method {
            "grid" => Method::Grid,
            "theta" => Method::Theta,
            "zeta" => Method::Zeta,
            "nested" => Method::Nested,
            _ => return Err(format!("no search is called {method}")),
        };
        let size = [self.width() as i32, self.height() as i32];
        let spot = |spot: &[i32]| match *spot {
            [x, y] if (0..=size[0]).contains(&x) && (0..=size[1]).contains(&y) => Ok([x, y]),
            _ => Err("start and goal must be on the map".to_string()),
        };
        self.search = Some(self.walls.search(spot(start)?, spot(goal)?, method));
        Ok(())
    }

    /// Five numbers for each step. A look is 0, the spot, the size of the ellipse and 0. A new spot
    /// is 1, the spot, and the one before it.
    pub fn steps(&self) -> Vec<f64> {
        let steps = self.search.iter().flat_map(|search| &search.steps);
        steps
            .flat_map(|step| match *step {
                Step::Look { at: [x, y], size } => [0.0, x.into(), y.into(), size, 0.0],
                Step::Reach {
                    at: [x, y],
                    from: [a, b],
                } => [1.0, x.into(), y.into(), a.into(), b.into()],
            })
            .collect()
    }

    /// Columns and rows of the spots where the way bends, or nothing if there is none.
    pub fn way(&self) -> Vec<i32> {
        let way = self.search.iter().flat_map(|search| &search.way);
        way.flatten().copied().collect()
    }

    /// Length of the way, or infinity.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> f64 {
        self.search.as_ref().map_or(f64::INFINITY, |s| s.length)
    }

    /// How often the search looked at a cell of the map.
    #[wasm_bindgen(getter)]
    pub fn reads(&self) -> usize {
        self.search.as_ref().map_or(0, |s| s.reads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_large_maps_have_a_way() {
        for kind in ["open", "rocks", "dense", "rooms"] {
            let mut map = AngleMap::large(kind, 200, 1).unwrap();
            let mut length = |method| {
                map.search(&[3, 90], &[190, 120], method).unwrap();
                assert!(!map.steps().is_empty() && map.reads() > 0);
                map.length()
            };
            let [grid, theta, zeta, nested] = ["grid", "theta", "zeta", "nested"].map(&mut length);
            assert!(grid.is_finite() && (zeta - nested).abs() < 1e-9, "{kind}");
            assert!(zeta <= theta + 1e-9 && theta < grid);
        }
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(AngleMap::new("").is_err() && AngleMap::new("..\n.").is_err());
        assert!(AngleMap::large("sea", 100, 1).is_err());
        let mut map = AngleMap::new("...\n...").unwrap();
        assert!(map.search(&[0, 0], &[4, 0], "zeta").is_err());
        assert!(map.search(&[0], &[1, 0], "zeta").is_err());
        assert!(map.search(&[0, 0], &[3, 2], "eta").is_err());
        assert!(map.search(&[0, 0], &[3, 2], "zeta").is_ok());
        assert_eq!(map.way(), [0, 0, 3, 2]);
    }
}
