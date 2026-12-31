//! One surface from the particles of a liquid, in the space of the picture.
//!
//! Sources: W. van der Laan, S. Green and M. Sainz, *Screen Space Fluid Rendering with Curvature
//! Flow*, 2009; N. Truong and C. Yuksel, *A Narrow-Range Filter for Screen-Space Fluid Rendering*,
//! 2018. The view is parallel, `x` goes right, `y` down, and `z` is the distance from the eye.

/// How a pixel uses the distances around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    /// All neighbors count, so that borders melt.
    Blur,
    /// The more the distance differs, the less a neighbor counts.
    Bilateral,
    /// Much nearer neighbors do not count, and much farther ones count as only a bit farther.
    NarrowRange,
}

/// What the eye sees of a liquid.
///
/// ```
/// use algorithms::rendering::fluid_surface::{Filter, Front};
///
/// let front = Front::new(32, 32, &[[16.0, 16.0, 50.0]], 10.0);
/// assert_eq!(front.depth(16, 16), Some(40.0));
/// assert_eq!(front.depth(0, 0), None);
/// let smooth = front.smoothed(Filter::NarrowRange, 6);
/// assert!(smooth.depth(16, 16) > Some(40.0));
/// ```
#[derive(Clone, Debug)]
pub struct Front {
    /// Pixels in a row.
    pub width: usize,
    /// Number of rows.
    pub height: usize,
    /// Radius of the particles in pixels.
    pub radius: f32,
    /// Distance to the nearest particle, or infinity.
    depths: Vec<f32>,
    /// The way of the ray through all particles.
    ways: Vec<f32>,
}

impl Front {
    /// Draws particles as balls. All lengths are in pixels.
    #[must_use]
    pub fn new(width: usize, height: usize, particles: &[[f32; 3]], radius: f32) -> Self {
        let mut front = Self {
            width,
            height,
            radius,
            depths: vec![f32::INFINITY; width * height],
            ways: vec![0.0; width * height],
        };
        let range = |middle: f32, most: usize| {
            let end = |v: f32| v.clamp(0.0, most as f32) as usize;
            end((middle - radius).floor())..end((middle + radius).ceil() + 1.0)
        };
        for &[x, y, z] in particles {
            for row in range(y, height) {
                for column in range(x, width) {
                    let (dx, dy) = (column as f32 - x, row as f32 - y);
                    let square = radius * radius - dx * dx - dy * dy;
                    if square > 0.0 {
                        let half = square.sqrt();
                        let at = row * width + column;
                        front.depths[at] = front.depths[at].min(z - half);
                        front.ways[at] += 2.0 * half;
                    }
                }
            }
        }
        front
    }

    /// Distance to the liquid at a pixel, if there is some.
    #[must_use]
    pub fn depth(&self, x: usize, y: usize) -> Option<f32> {
        Some(self.depths[y * self.width + x]).filter(|d| d.is_finite())
    }

    /// The way of the ray through all particles at a pixel. Particles overlap, so it is too long.
    #[must_use]
    pub fn way(&self, x: usize, y: usize) -> f32 {
        self.ways[y * self.width + x]
    }

    /// Averages the distances up to `reach` pixels away, first along the rows and then along the
    /// columns. A second round with half of the reach takes away what is left of the balls. The ways
    /// get a blur, or each ball would leave a stain.
    #[must_use]
    pub fn smoothed(&self, filter: Filter, reach: usize) -> Self {
        let mut front = self.clone();
        for reach in [reach, reach / 2].into_iter().filter(|r| *r > 0) {
            front.average(filter, reach, 1);
            front.average(filter, reach, self.width);
        }
        if reach > 0 {
            front.blur_ways(1);
            front.blur_ways(self.width);
        }
        front
    }

    /// Weights of a bell curve for the neighbors 1, 2, … pixels away.
    fn bell(reach: usize) -> Vec<f32> {
        let narrow = -2.0 / (reach * reach) as f32;
        (1..=reach)
            .map(|i| (narrow * (i * i) as f32).exp())
            .collect()
    }

    /// Place of a pixel in its row or column, and the length of that.
    fn along(&self, at: usize, stride: usize) -> (usize, usize) {
        if stride == 1 {
            (at % self.width, self.width)
        } else {
            (at / self.width, self.height)
        }
    }

    fn blur_ways(&mut self, stride: usize) {
        let bell = Self::bell((1.6 * self.radius).ceil().max(1.0) as usize);
        let whole = 1.0 + 2.0 * bell.iter().sum::<f32>();
        let old = self.ways.clone();
        for (at, &here) in old.iter().enumerate() {
            let (place, end) = self.along(at, stride);
            let mut sum = here;
            for (i, weight) in (1..).zip(&bell) {
                if i <= place {
                    sum += weight * old[at - i * stride];
                }
                if place + i < end {
                    sum += weight * old[at + i * stride];
                }
            }
            self.ways[at] = sum / whole;
        }
    }

    /// `stride` is the distance of neighbors in the list of pixels.
    fn average(&mut self, filter: Filter, reach: usize, stride: usize) {
        let old = self.depths.clone();
        let radius = self.radius;
        let bell = Self::bell(reach);
        for (at, &here) in old.iter().enumerate() {
            if !here.is_finite() {
                continue;
            }
            let (place, end) = self.along(at, stride);
            let (mut sum, mut weights) = (here, 1.0);
            for i in 1..=reach.min(place).min(end - 1 - place) {
                let pair = [old[at - i * stride], old[at + i * stride]];
                // Only pairs count, because half of a slope would move the border.
                if pair.iter().any(|d| !d.is_finite()) {
                    continue;
                }
                let near = bell[i - 1];
                match filter {
                    Filter::Blur => {
                        sum += near * (pair[0] + pair[1]);
                        weights += 2.0 * near;
                    }
                    Filter::Bilateral => {
                        for d in pair {
                            let off = (d - here) / radius;
                            let weight = near * (-off * off).exp();
                            sum += weight * d;
                            weights += weight;
                        }
                    }
                    Filter::NarrowRange => {
                        if pair[0].min(pair[1]) < here - 5.0 * radius {
                            continue;
                        }
                        let most = here + 1.2 * radius;
                        sum += near * (pair[0].min(most) + pair[1].min(most));
                        weights += 2.0 * near;
                    }
                }
            }
            self.depths[at] = sum / weights;
        }
    }

    /// The unit normal at a pixel, with `z` toward the eye.
    ///
    /// Of the two neighbors in a direction, the closer one counts, so that borders stay sharp.
    #[must_use]
    pub fn normal(&self, x: usize, y: usize) -> Option<[f32; 3]> {
        let here = self.depth(x, y)?;
        let slope = |before: Option<f32>, after: Option<f32>| match (
            before.map(|d| here - d),
            after.map(|d| d - here),
        ) {
            (Some(a), Some(b)) if (a.abs() - b.abs()).abs() < 0.3 * self.radius => 0.5 * (a + b),
            (Some(a), Some(b)) if b.abs() < a.abs() => b,
            (a, b) => a.or(b).unwrap_or(0.0),
        };
        let at = |x: usize, y: usize| {
            let inside = x < self.width && y < self.height;
            inside.then(|| self.depth(x, y)).flatten()
        };
        let across = slope(at(x.wrapping_sub(1), y), at(x + 1, y));
        let down = slope(at(x, y.wrapping_sub(1)), at(x, y + 1));
        let length = (across * across + down * down + 1.0).sqrt();
        Some([across / length, down / length, 1.0 / length])
    }
}
