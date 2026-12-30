//! Fractional Brownian motion: octave summation over a base 2D noise.

/// One layer of [`fbm_2d`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Octave {
    /// How much finer it is than the first layer.
    pub frequency: f64,
    /// How strong it is, compared to the first layer.
    pub amplitude: f64,
}

/// The layers of [`fbm_2d`], from the coarsest to the finest.
///
/// # Examples
///
/// ```
/// use mathlib::noise::octaves;
///
/// let last = octaves(4, 2.0, 0.5).last().unwrap();
/// assert_eq!((last.frequency, last.amplitude), (8.0, 0.125));
/// ```
#[inline]
pub fn octaves(count: u32, lacunarity: f64, persistence: f64) -> impl Iterator<Item = Octave> {
    let mut next = Octave {
        frequency: 1.0,
        amplitude: 1.0,
    };
    (0..count).map(move |_| {
        let layer = next;
        next.amplitude *= persistence;
        next.frequency *= lacunarity;
        layer
    })
}

/// FBM: sum over octaves of `amplitude * noise(frequency * x, frequency * y)`.
///
/// `lacunarity` multiplies frequency each octave; `persistence` multiplies amplitude each octave.
/// Result is normalized by the sum of amplitudes so the output stays bounded.
/// Typical values: lacunarity 2.0, persistence 0.5.
///
/// Noise such as [`perlin_2d`](super::perlin_2d) is 0 at all corners of its grid. With a lacunarity of
/// exactly 2, the corners of the first layer are corners of all others too, and the sum is 0 there. A
/// value next to it, such as 2.03, avoids that.
#[inline]
pub fn fbm_2d<F>(x: f64, y: f64, octaves: u32, lacunarity: f64, persistence: f64, noise: F) -> f64
where
    F: Fn(f64, f64) -> f64,
{
    let (mut value, mut max_value) = (0.0, 0.0);
    for layer in self::octaves(octaves, lacunarity, persistence) {
        value += layer.amplitude * noise(x * layer.frequency, y * layer.frequency);
        max_value += layer.amplitude;
    }
    value / max_value
}

/// What each layer adds to [`fbm_2d`]. The sum of all parts is its value.
#[must_use]
pub fn fbm_2d_parts<F>(
    x: f64,
    y: f64,
    octaves: u32,
    lacunarity: f64,
    persistence: f64,
    noise: F,
) -> Vec<f64>
where
    F: Fn(f64, f64) -> f64,
{
    let layers = || self::octaves(octaves, lacunarity, persistence);
    let max_value: f64 = layers().map(|layer| layer.amplitude).sum();
    layers()
        .map(|layer| layer.amplitude * noise(x * layer.frequency, y * layer.frequency) / max_value)
        .collect()
}
