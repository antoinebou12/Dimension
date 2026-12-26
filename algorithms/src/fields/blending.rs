//! Copy a part of a picture into another one without a visible border.
//!
//! The eye sees differences between neighbors much better than slow changes. So keep the
//! differences of the copied part, let its border have the colors of the new picture, and solve for
//! the brightness in between. This is a Poisson equation, the same as for heat on a plate.

use super::diffusion::{ConjugateGradient, POISSON, Plate};

/// Replaces the pixels of `picture` where `mask` is true by the ones of `patch`, and fits their
/// brightness to the pixels around them.
///
/// Both pictures have one number per pixel, row by row. Call it once for red, green and blue each.
/// The new values can lie a little outside of the range of the old ones. Returns the number of
/// iterations of the solver.
///
/// Pérez, Gangnet and Blake, *Poisson image editing*, 2003.
///
/// # Panics
///
/// If the pictures and the mask do not have the same size.
///
/// # Examples
///
/// ```
/// use algorithms::fields::blending::blend;
///
/// // The patch is 100 brighter, but it goes up by 1 from pixel to pixel like the picture.
/// let mut picture = [1.0, 2.0, 0.0, 0.0, 5.0, 6.0];
/// let patch = [101.0, 102.0, 103.0, 104.0, 105.0, 106.0];
/// blend(&mut picture, &patch, 6, &[false, false, true, true, false, false]);
/// let expected = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
/// assert!(picture.iter().zip(&expected).all(|(a, b)| (a - b).abs() < 1e-3));
/// ```
pub fn blend(picture: &mut [f64], patch: &[f64], width: usize, mask: &[bool]) -> usize {
    assert_eq!(
        picture.len(),
        patch.len(),
        "the pictures must be equally large"
    );
    assert_eq!(picture.len(), mask.len(), "the mask must cover the picture");
    let plate = Plate {
        width,
        fixed: mask.iter().map(|inside| !inside).collect(),
    };
    // Inside, the new pixels shall differ from their neighbors like the pixels of the patch.
    let mut wanted = vec![0.0; patch.len()];
    plate.laplacian(patch, &mut wanted);
    wanted.iter_mut().for_each(|w| *w = -*w);
    ConjugateGradient::default().solve(&plate, POISSON, picture, &wanted, 1e-5, 2000)
}
