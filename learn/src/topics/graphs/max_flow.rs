//! Bindings of `algorithms::graphs::max_flow`.

use algorithms::graphs::max_flow::{Flow, Hint, Net, cut_out};
use algorithms::images::picture::{brightness, lighthouse};
use wasm_bindgen::prelude::*;

/// The largest flow through a net, and how the search found it.
#[wasm_bindgen]
pub struct PipeFlow {
    flow: Flow,
    pipes: usize,
}

#[wasm_bindgen]
impl PipeFlow {
    /// `pipes` has both ends of each pipe. All goes from the first to the last place.
    #[wasm_bindgen(constructor)]
    pub fn new(places: usize, pipes: &[u32], widths: &[f64]) -> Result<Self, String> {
        let pairs = super::pairs(places, pipes)?;
        let good = |w: &f64| w.is_finite() && *w >= 0.0;
        if places < 2 || pairs.len() != widths.len() || !widths.iter().all(good) {
            return Err("each pipe needs a width".to_string());
        }
        let mut net = Net::new(places);
        for ([from, to], &width) in pairs.into_iter().zip(widths) {
            net.pipe(from, to, width);
        }
        Ok(Self {
            flow: net.flow(0, places - 1),
            pipes: widths.len(),
        })
    }

    #[wasm_bindgen(getter)]
    pub fn total(&self) -> f64 {
        self.flow.total
    }

    /// Number of times that the search sent something.
    #[wasm_bindgen(getter)]
    pub fn pushes(&self) -> usize {
        self.flow.pushes.len()
    }

    /// What this push changed in each pipe.
    pub fn push(&self, number: usize) -> Vec<f64> {
        let mut change = vec![0.0; self.pipes];
        if let Some(push) = self.flow.pushes.get(number) {
            for &(pipe, forward) in &push.pipes {
                change[pipe] += if forward { push.amount } else { -push.amount };
            }
        }
        change
    }

    /// 1 for each place on the side of the source.
    #[wasm_bindgen(js_name = nearSource)]
    pub fn near_source(&self) -> Vec<u8> {
        self.flow
            .near_source
            .iter()
            .map(|&near| near.into())
            .collect()
    }
}

/// The brightness of the test picture from 0 to 1, row by row from the top.
#[wasm_bindgen(js_name = cutPicture)]
pub fn cut_picture(width: usize, height: usize) -> Result<Vec<f64>, String> {
    if !(8..=400).contains(&width) || !(8..=400).contains(&height) {
        return Err("this size is not possible".to_string());
    }
    let gray = brightness(&lighthouse(width, height));
    Ok(gray.into_iter().map(|v| f64::from(v) / 255.0).collect())
}

/// Takes an object out of a picture. In `hints`, 1 is the object, 2 the background, and 0 unknown.
#[wasm_bindgen(js_name = cutOut)]
pub fn cut_out_object(
    picture: &[f64],
    width: usize,
    hints: &[u8],
    smooth: f64,
) -> Result<Vec<u8>, String> {
    let whole = width > 0 && picture.len().is_multiple_of(width);
    if !whole || hints.len() != picture.len() || !(0.0..=1000.0).contains(&smooth) {
        return Err("the hints must fit the picture".to_string());
    }
    let hints: Vec<_> = hints
        .iter()
        .map(|hint| match hint {
            1 => Hint::Object,
            2 => Hint::Background,
            _ => Hint::Unknown,
        })
        .collect();
    let object = cut_out(picture, width, &hints, smooth);
    Ok(object.into_iter().map(u8::from).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pushes_add_up() {
        let pipes = [0, 1, 0, 2, 1, 2, 1, 3, 2, 3];
        let flow = PipeFlow::new(4, &pipes, &[3.0, 2.0, 5.0, 1.0, 9.0]).unwrap();
        assert_eq!(flow.total(), 5.0);
        let mut sum = [0.0; 5];
        for number in 0..flow.pushes() {
            for (sum, change) in sum.iter_mut().zip(flow.push(number)) {
                *sum += change;
            }
        }
        assert_eq!((sum[0] + sum[1], sum[3] + sum[4]), (5.0, 5.0));
        assert_eq!(flow.near_source(), [1, 0, 0, 0]);
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(PipeFlow::new(2, &[0, 2], &[1.0]).is_err());
        assert!(PipeFlow::new(2, &[0, 1], &[-1.0]).is_err());
        assert!(PipeFlow::new(2, &[0, 1], &[]).is_err());
        assert!(cut_picture(1, 1).is_err());
        assert!(cut_out_object(&[0.0; 4], 3, &[0; 4], 1.0).is_err());
        assert!(cut_out_object(&[0.0; 4], 2, &[0; 4], f64::NAN).is_err());
        assert_eq!(
            cut_out_object(&[0.1, 0.9], 2, &[2, 1], 1.0).unwrap(),
            [0, 1]
        );
    }
}
