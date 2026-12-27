//! Bindings of the searches in `algorithms::optimization` that only know heights, for the page that
//! compares them.

use super::newton::{area, cells, shades};
use algorithms::optimization::differential_evolution::{Evolution, Rules};
use algorithms::optimization::guessing::{Climber, Guesser};
use algorithms::optimization::swarm::{Pulls, Swarm};
use algorithms::optimization::terrain::Terrain;
use wasm_bindgen::prelude::*;

/// Particles of the swarm, and members of the evolution.
const GROUP: usize = 30;

pub(super) fn terrain(name: &str) -> Result<Terrain, String> {
    match name {
        "bowl" => Ok(Terrain::Bowl),
        "canyon" => Ok(Terrain::Canyon),
        "banana" => Ok(Terrain::Banana),
        "eggs" => Ok(Terrain::EggBox),
        "decoy" => Ok(Terrain::Decoy),
        "needle" => Ok(Terrain::Needle),
        _ => Err(format!("unknown terrain {name}")),
    }
}

/// How many numbers a place has.
pub(super) fn dimensions(size: usize) -> Result<usize, String> {
    (1..=20)
        .contains(&size)
        .then_some(size)
        .ok_or_else(|| "a place has 1 to 20 numbers".into())
}

/// Half the width of a terrain, its lowest point in the plane, and the height that counts as found.
#[wasm_bindgen(js_name = terrainFacts)]
pub fn facts(name: &str) -> Result<Vec<f64>, String> {
    let terrain = terrain(name)?;
    let (x, y) = (terrain.lowest(0), terrain.lowest(1));
    Ok(vec![terrain.half(), x, y, terrain.goal()])
}

/// Heights of a terrain as a picture, from 0 for the lowest place to 1 for the highest.
///
/// `area` has the left, bottom, right and top end.
#[wasm_bindgen(js_name = terrainPicture)]
pub fn picture(name: &str, area_: &[f64], columns: usize, rows: usize) -> Result<Vec<f32>, String> {
    let terrain = terrain(name)?;
    let heights: Vec<f64> = cells(area(area_)?, columns.min(1000), rows.min(1000))
        .iter()
        .map(|place| terrain.at(place))
        .collect();
    let part = match terrain {
        Terrain::EggBox | Terrain::Decoy | Terrain::Needle => 0.5,
        _ => 0.01,
    };
    Ok(shades(&heights, part))
}

enum Method {
    Guess(Guesser, Vec<f64>),
    Climb(Climber),
    Swarm(Swarm),
    Evolution(Evolution),
}

/// One search on a terrain. It counts how often it looks at a height.
#[wasm_bindgen]
pub struct Searcher {
    method: Method,
    terrain: Terrain,
    looks: usize,
}

#[wasm_bindgen]
impl Searcher {
    /// `method` is `guess`, `climb`, `swarm` or `evolution`. `size` is how many numbers it looks
    /// for.
    #[wasm_bindgen(constructor)]
    pub fn new(method: &str, name: &str, size: usize, seed: u32) -> Result<Self, String> {
        let (terrain, size) = (terrain(name)?, dimensions(size)?);
        let (half, seed) = (terrain.half(), seed.into());
        let height = |place: &[f64]| terrain.at(place);
        let (method, looks) = match method {
            "guess" => (Method::Guess(Guesser::new(size, half, seed), vec![]), 0),
            "climb" => (Method::Climb(Climber::new(size, half, seed, height)), 1),
            "swarm" => {
                let swarm = Swarm::new(size, half, GROUP, seed, height);
                (Method::Swarm(swarm), GROUP)
            }
            "evolution" => {
                let evolution = Evolution::new(size, half, GROUP, seed, height);
                (Method::Evolution(evolution), GROUP)
            }
            _ => return Err(format!("unknown method {method}")),
        };
        Ok(Self {
            method,
            terrain,
            looks,
        })
    }

    /// Searches until it has looked at this many heights since the start.
    #[wasm_bindgen(js_name = searchUntil)]
    pub fn search_until(&mut self, looks: usize) {
        let height = |place: &[f64]| self.terrain.at(place);
        while self.looks < looks.min(1_000_000) {
            match &mut self.method {
                Method::Guess(guesser, last) => *last = guesser.step(height).to_vec(),
                Method::Climb(climber) => {
                    climber.step(height);
                }
                Method::Swarm(swarm) => swarm.step(&Pulls::default(), height),
                Method::Evolution(evolution) => {
                    evolution.step(&Rules::default(), height);
                }
            }
            self.looks += 1;
        }
    }

    /// Where it is now, one place after another. A swarm and an evolution are at many places.
    pub fn places(&self) -> Vec<f64> {
        match &self.method {
            Method::Guess(_, last) => last.clone(),
            Method::Climb(climber) => climber.best().0.to_vec(),
            Method::Swarm(swarm) => swarm.places().to_vec(),
            Method::Evolution(evolution) => evolution.places().to_vec(),
        }
    }

    fn found(&self) -> (&[f64], f64) {
        match &self.method {
            Method::Guess(guesser, _) => guesser.best(),
            Method::Climb(climber) => climber.best(),
            Method::Swarm(swarm) => swarm.best(),
            Method::Evolution(evolution) => evolution.best(),
        }
    }

    /// The lowest place that it has seen.
    pub fn best(&self) -> Vec<f64> {
        self.found().0.to_vec()
    }

    /// The height there.
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> f64 {
        self.found().1
    }

    /// How many heights it has looked at.
    #[wasm_bindgen(getter)]
    pub fn looks(&self) -> usize {
        self.looks
    }
}

/// How many of a number of searches come close to the lowest point.
#[wasm_bindgen(js_name = searchHits)]
pub fn hits(
    method: &str,
    name: &str,
    size: usize,
    looks: usize,
    runs: u32,
    seed: u32,
) -> Result<u32, String> {
    let goal = terrain(name)?.goal();
    let mut hits = 0;
    for run in 0..runs.min(1000) {
        let mut searcher = Searcher::new(method, name, size, seed.wrapping_add(run))?;
        searcher.search_until(looks);
        hits += u32::from(searcher.height() < goal);
    }
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TERRAINS: [&str; 6] = ["bowl", "canyon", "banana", "eggs", "decoy", "needle"];
    const METHODS: [&str; 4] = ["guess", "climb", "swarm", "evolution"];

    #[test]
    fn every_method_works_on_every_terrain() {
        for name in TERRAINS {
            let [half, x, y, goal] = facts(name).unwrap()[..] else {
                panic!("four facts");
            };
            assert!(x.abs() < half && y.abs() < half && goal > 0.0);
            for method in METHODS {
                let mut searcher = Searcher::new(method, name, 2, 1).unwrap();
                let start = searcher.height();
                searcher.search_until(300);
                assert_eq!(searcher.looks(), 300);
                assert!(searcher.height() <= start && searcher.height() >= -1e-9);
                assert_eq!(searcher.best().len(), 2);
                let places = searcher.places();
                assert!(places.len() == 2 || places.len() == 2 * GROUP);
                assert!(places.iter().all(|v| v.abs() <= half));
            }
        }
    }

    #[test]
    fn a_picture_is_darkest_at_the_lowest_point() {
        for name in TERRAINS {
            let facts = facts(name).unwrap();
            let half = facts[0];
            let shades = picture(name, &[-half, -half, half, half], 101, 101).unwrap();
            assert!(shades.iter().all(|v| (0.0..=1.0).contains(v)));
            let darkest = (0..shades.len()).min_by(|&a, &b| shades[a].total_cmp(&shades[b]));
            let cell = darkest.unwrap();
            let step = 2.0 * half / 101.0;
            let (x, y) = (
                -half + step * ((cell % 101) as f64 + 0.5),
                half - step * ((cell / 101) as f64 + 0.5),
            );
            let far = (x - facts[1]).hypot(y - facts[2]);
            // The floor of the banana is flat, so its darkest cell may be a bit further away.
            assert!(far < 0.2 * half, "{name} {far}");
        }
    }

    #[test]
    fn no_method_wins_everywhere() {
        let count = |method, name| hits(method, name, 2, 1000, 60, 1).unwrap();
        assert!(count("climb", "canyon") > count("swarm", "canyon"));
        assert!(count("swarm", "eggs") > count("climb", "eggs") + 30);
        assert!(count("evolution", "decoy") > count("swarm", "decoy"));
        assert!(count("guess", "needle") >= count("swarm", "needle"));
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(facts("moon").is_err() && hits("guess", "moon", 2, 9, 9, 1).is_err());
        assert!(Searcher::new("moon", "bowl", 2, 1).is_err());
        assert!(Searcher::new("guess", "bowl", 0, 1).is_err());
        assert!(picture("bowl", &[1.0, 0.0, 0.0, 1.0], 5, 5).is_err());
        assert!(
            Searcher::new("guess", "bowl", 2, 1)
                .unwrap()
                .places()
                .is_empty()
        );
    }
}
