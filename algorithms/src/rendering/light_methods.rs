//! One picture, several ways to compute its light, to see which way is good for which scene.
//!
//! A [`Painting`] grows round by round. Each round gives every pixel another random path, and the
//! picture is the average. All methods share the scenes, the camera and the materials, so a
//! comparison after the same time is fair.

use super::path_tracing::mis::{Search, trace};
use super::path_tracing::{Camera, Collected, Film, Ray, Scene};
use super::photon_mapping::{self, PhotonMap, next_radius, shoot};
use super::vector::{Vec3, vec3};
use crate::statistic::Pcg32;

/// The longest path. Chance ends almost all of them much earlier.
const LONGEST: u32 = 100;

/// A way to compute the light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Method {
    /// Paths from the eye.
    Paths {
        /// How they look for lamps.
        search: Search,
        /// The longest path. With 1, only light that comes straight from a lamp counts.
        bounces: u32,
        /// Paths per pixel and round.
        paths: u32,
    },
    /// Photons from the lamps.
    Photons {
        /// Photons per map.
        count: u32,
        /// The radius of the circle that collects them, in the first round.
        radius: f64,
        /// Makes a new map with a smaller circle for each round. Without it, the first map stays,
        /// and so do its noise and its blur.
        progressive: bool,
    },
}

impl Method {
    /// Paths of any length that look for lamps in one way.
    #[must_use]
    pub fn paths(search: Search) -> Self {
        Self::Paths {
            search,
            bounces: LONGEST,
            paths: 1,
        }
    }
}

/// A picture that gets better round by round.
#[derive(Debug, Clone)]
pub struct Painting {
    scene: Scene,
    camera: Camera,
    method: Method,
    width: usize,
    height: usize,
    film: Film,
    /// How much light rays along the reflection and rays to a lamp have found, for each pixel.
    finders: Vec<[f64; 2]>,
    /// For the noise of each pixel: the last eye ray, the brightness of its path, and the sum of the
    /// squared differences between two paths with the same eye ray.
    pairs: Vec<(Ray, f64, f64)>,
    random: Pcg32,
    map: Option<PhotonMap>,
    pixel: usize,
    rounds: u32,
}

impl Painting {
    /// An empty picture.
    #[must_use]
    pub fn new(
        (scene, camera): (Scene, Camera),
        [width, height]: [usize; 2],
        method: Method,
        seed: u64,
    ) -> Self {
        Self {
            scene,
            camera,
            method,
            width,
            height,
            film: Film::new(width, height, seed),
            finders: vec![[0.0; 2]; width * height],
            pairs: vec![(camera.ray(0.0, 0.0), 0.0, 0.0); width * height],
            random: Pcg32::new(seed),
            map: None,
            pixel: 0,
            rounds: 0,
        }
    }

    /// Works on this many more pixels, row by row. A new round of photons starts by itself.
    pub fn paint(&mut self, pixels: usize) {
        for _ in 0..pixels {
            if self.pixel == 0 {
                self.start_round();
            }
            self.paint_pixel(self.pixel);
            self.pixel += 1;
            if self.pixel == self.width * self.height {
                self.pixel = 0;
                self.rounds += 1;
            }
        }
    }

    fn start_round(&mut self) {
        let Method::Photons {
            count,
            radius,
            progressive,
        } = self.method
        else {
            return;
        };
        let radius = match &self.map {
            Some(_) if !progressive => return,
            Some(map) => next_radius(map.radius(), self.rounds),
            None => radius,
        };
        let photons = shoot(&self.scene, count, &mut self.random, |_| ());
        self.map = Some(PhotonMap::new(photons, radius));
    }

    fn paint_pixel(&mut self, index: usize) {
        let (column, row) = (index % self.width, index / self.width);
        let scale = 2.0 / self.height as f64;
        let paths = match self.method {
            Method::Paths { paths, .. } => paths,
            Method::Photons { .. } => 1,
        };
        for _ in 0..paths {
            let random = &mut self.random;
            // Each eye ray is used twice. The two answers differ only because of the search for light.
            let second = self.film.collected(index).paths % 2 == 1;
            let ray = if second {
                self.pairs[index].0
            } else {
                let x = (column as f64 + random.unit() - 0.5 * self.width as f64) * scale;
                let y = (0.5 * self.height as f64 - row as f64 - random.unit()) * scale;
                self.camera.ray(x, y)
            };
            let mut found = match (self.method, &self.map) {
                (Method::Photons { .. }, Some(map)) => {
                    photon_mapping::trace(map, &self.scene, ray, random)
                }
                (
                    Method::Paths {
                        search, bounces, ..
                    },
                    _,
                ) => trace(&self.scene, ray, search, bounces, random),
                (Method::Photons { .. }, None) => unreachable!("each round starts with a map"),
            };
            // A lamp that you see is white at most, as on a screen. This makes its edge smooth.
            let Vec3 { x, y, z } = found.seen;
            found.seen = vec3(x.min(1.0), y.min(1.0), z.min(1.0));
            let light = found.total();
            let brightness = light.brightness();
            let (last_ray, last, squares) = &mut self.pairs[index];
            if second {
                *squares += (brightness - *last).powi(2);
            }
            (*last_ray, *last) = (ray, brightness);
            self.finders[index][0] += found.by_surface.brightness();
            self.finders[index][1] += found.by_lamp.brightness();
            self.film.add(
                index,
                Collected {
                    light,
                    squares: light.brightness().powi(2),
                    paths: 1,
                },
            );
        }
    }

    /// Rounds that are complete.
    #[must_use]
    pub fn rounds(&self) -> u32 {
        self.rounds
    }

    /// The average light of a pixel, row by row from the top.
    #[must_use]
    pub fn color(&self, index: usize) -> Vec3 {
        self.film.color(index)
    }

    /// How much light a pixel got from rays along the reflection and from rays to a lamp, with
    /// their weights.
    #[must_use]
    pub fn finders(&self, index: usize) -> [f64; 2] {
        let paths = f64::from(self.film.collected(index).paths.max(1));
        self.finders[index].map(|light| light / paths)
    }

    /// The noise that comes from the search for light: the usual error of a pixel as a part of the
    /// brightness around it.
    ///
    /// Each square of 8 × 8 pixels counts the same, whether it is dark or bright. Edges inside of a
    /// pixel do not count, and the number knows nothing about the blur of photon maps. It is not a
    /// number before each pixel has two paths.
    #[must_use]
    pub fn noise(&self) -> f64 {
        const SIDE: usize = 8;
        let across = self.width.div_ceil(SIDE);
        let mut squares = vec![[0.0; 3]; across * self.height.div_ceil(SIDE)];
        for (index, (_, _, square)) in self.pairs.iter().enumerate() {
            let paths = self.film.collected(index).paths;
            // Two random numbers differ by twice their variance, on the average of the squares.
            let variance = 0.5 * square / f64::from(paths / 2);
            let (x, y) = (index % self.width / SIDE, index / self.width / SIDE);
            let [error, brightness, count] = &mut squares[x + across * y];
            *error += variance / f64::from(paths);
            *brightness += self.color(index).brightness();
            *count += 1.0;
        }
        squares.retain(|[_, brightness, _]| *brightness > 0.0);
        let sum: f64 = (squares.iter())
            .map(|[error, brightness, count]| error * count / (brightness * brightness))
            .sum();
        (sum / squares.len() as f64).sqrt()
    }

    /// What the picture shows, and from where.
    #[must_use]
    pub fn stage(&self) -> (&Scene, &Camera) {
        (&self.scene, &self.camera)
    }

    /// The photons of this round.
    #[must_use]
    pub fn map(&self) -> Option<&PhotonMap> {
        self.map.as_ref()
    }
}
