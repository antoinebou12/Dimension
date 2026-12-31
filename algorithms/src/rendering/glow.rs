//! The color of hot things: why a coal is red and the sun is white.
//!
//! Everything hot sends out light of all colors, and the hotter it is, the more blue is in it
//! (Planck, 1900). The eye mixes them to one color. Three curves tell how much each wavelength
//! counts.
//!
//! Wyman, Sloan and Shirley, *Simple Analytic Approximations to the CIE XYZ Color Matching
//! Functions*, 2013.

/// How bright a wavelength in meters is at a temperature in kelvins, for something that is black
/// when it is cold. The unit is watts for each square meter, meter of wavelength and steradian.
#[must_use]
pub fn planck(wavelength: f64, kelvins: f64) -> f64 {
    // 2hc² and hc/k, from the constants of Planck and Boltzmann and the speed of light.
    const POWER: f64 = 1.191_042_972e-16;
    const LENGTH: f64 = 1.438_776_877e-2;
    POWER / (wavelength.powi(5) * (LENGTH / (wavelength * kelvins)).exp_m1())
}

/// How strongly the eye reacts to a wavelength in nanometers: the curves x, y and z of the CIE.
fn eye(nanometers: f64) -> [f64; 3] {
    let bell = |height: f64, middle: f64, left: f64, right: f64| {
        let width = if nanometers < middle { left } else { right };
        height * (-0.5 * ((nanometers - middle) / width).powi(2)).exp()
    };
    [
        bell(1.056, 599.8, 37.9, 31.0)
            + bell(0.362, 442.0, 16.0, 26.7)
            + bell(-0.065, 501.1, 20.4, 26.2),
        bell(0.821, 568.8, 46.9, 40.5) + bell(0.286, 530.9, 16.3, 31.1),
        bell(1.217, 437.0, 11.8, 36.0) + bell(0.681, 459.0, 26.0, 13.8),
    ]
}

/// Red, green and blue of something with this temperature, as amounts of light. Screens can not
/// show the pure red of a dark coal, so nothing goes below 0.
///
/// # Examples
///
/// ```
/// use algorithms::rendering::glow::glow;
///
/// let [red, green, blue] = glow(1200.0);
/// assert!(red > 3.0 * green && green > 3.0 * blue);
/// // The surface of the sun is almost white.
/// let [red, _, blue] = glow(5800.0);
/// assert!((red / blue - 1.0).abs() < 0.3);
/// ```
#[must_use]
pub fn glow(kelvins: f64) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for k in 0..80 {
        let nanometers = 382.5 + 5.0 * f64::from(k);
        let light = 5e-9 * planck(1e-9 * nanometers, kelvins);
        for (sum, share) in sum.iter_mut().zip(eye(nanometers)) {
            *sum += light * share;
        }
    }
    let [x, y, z] = sum;
    [
        3.2406 * x - 1.5372 * y - 0.4986 * z,
        -0.9689 * x + 1.8758 * y + 0.0415 * z,
        0.0557 * x - 0.2040 * y + 1.0570 * z,
    ]
    .map(|light| light.max(0.0))
}
