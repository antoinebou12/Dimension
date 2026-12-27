use crate::convert::require;
use algorithms::rendering::gaussian_splatting::{Blob, Camera, Renderer, Style};
use algorithms::rendering::path_tracing::{self, Film, Settings, cornell_box};
use algorithms::rendering::{line, rasterizer, splat_scene};
use pyo3::prelude::*;

/// Center, size along its three axes, turn as a quaternion w, x, y, z, color, and opacity.
type PlainBlob = ([f32; 3], [f32; 3], [f32; 4], [f32; 3], f32);

/// From shapes and light to pixels.
#[pymodule]
pub mod rendering {
    use super::*;

    /// Draws a room with a lamp, a mirror ball and a glass ball by following random light paths.
    ///
    /// Returns red, green and blue bytes, row by row from the top. More `paths` per pixel give less
    /// noise.
    #[pyfunction]
    #[pyo3(signature = (width, height, paths=16, bounces=1000, seed=1))]
    fn trace_room(
        py: Python<'_>,
        width: u16,
        height: u16,
        paths: u32,
        bounces: u32,
        seed: u64,
    ) -> PyResult<Vec<u8>> {
        require(width > 0 && height > 0, "the picture needs pixels")?;
        let settings = Settings {
            bounces,
            ask_lamps: true,
        };
        let pixels = usize::from(width) * usize::from(height);
        // Other threads of Python can go on during this time.
        Ok(py.detach(|| {
            let (scene, camera) = cornell_box();
            let mut film = Film::new(width.into(), height.into(), seed);
            let color = |index| {
                for _ in 0..paths {
                    film.sample(index, &scene, &camera, settings, |_| {});
                }
                film.color(index).to_srgb()
            };
            (0..pixels).flat_map(color).collect()
        }))
    }

    /// Draws soft blobs over white, from the farthest to the nearest (3D Gaussian splatting).
    ///
    /// A blob is a tuple of its center (x, y, z), its size along its three axes, its turn as a
    /// quaternion (w, x, y, z), its color from 0 to 1, and its opacity. The camera looks at `target`
    /// from a `distance`, and `yaw` and `pitch` turn it around, in radians. Returns red, green and
    /// blue bytes, row by row from the top.
    #[pyfunction]
    #[pyo3(signature = (blobs, width, height, target=[0.0; 3], distance=5.0, yaw=0.5, pitch=0.4, focal=1.5))]
    #[expect(clippy::too_many_arguments, reason = "they have names in Python")]
    fn draw_blobs(
        blobs: Vec<PlainBlob>,
        width: u16,
        height: u16,
        target: [f32; 3],
        distance: f32,
        yaw: f32,
        pitch: f32,
        focal: f32,
    ) -> PyResult<Vec<u8>> {
        require(
            distance > 0.0 && focal > 0.0,
            "distance and focal must be more than 0",
        )?;
        let finite = |(center, size, turn, color, opacity): &PlainBlob| {
            let mut all = center
                .iter()
                .chain(size)
                .chain(turn)
                .chain(color)
                .chain([opacity]);
            all.all(|v| v.is_finite())
        };
        require(
            blobs.iter().all(finite),
            "all numbers of a blob must be finite",
        )?;
        let blobs: Vec<Blob> = blobs
            .into_iter()
            .map(|(center, size, turn, color, opacity)| Blob {
                center,
                size,
                turn,
                color,
                opacity,
            })
            .collect();
        let picture = [width.into(), height.into()];
        let camera = Camera::orbit(target, distance, [yaw, pitch], focal, picture);
        let mut renderer = Renderer::default();
        renderer.draw(&blobs, &camera, Style::default());
        let pixels = renderer.pixels().iter();
        // What the blobs let through shows the white behind them.
        let bytes = pixels.flat_map(|&[r, g, b, open]| {
            [r, g, b].map(|v| ((v + open).clamp(0.0, 1.0) * 255.0).round() as u8)
        });
        Ok(bytes.collect())
    }

    /// The blobs of a small island with a tree, a house and a pond, for `draw_blobs`.
    #[pyfunction]
    fn island() -> Vec<PlainBlob> {
        let plain = |b: Blob| (b.center, b.size, b.turn, b.color, b.opacity);
        splat_scene::island().into_iter().map(plain).collect()
    }

    /// The pixels (x, y) of a line between two pixels (Bresenham).
    #[pyfunction]
    fn draw_line(start: [i32; 2], end: [i32; 2]) -> PyResult<Vec<(i32, i32)>> {
        let near = |v: &i32| v.unsigned_abs() <= 1 << 20;
        let valid = start.iter().chain(&end).all(near);
        require(valid, "no coordinate may be more than 2 ** 20")?;
        let mut pixels = Vec::new();
        line::draw_line(start, end, |x, y, _| pixels.push((x, y)));
        Ok(pixels)
    }

    /// The pixels (x, y) whose centers are inside of a triangle, in a picture of this size.
    #[pyfunction]
    fn fill_triangle(corners: [[f32; 2]; 3], width: u16, height: u16) -> Vec<(usize, usize)> {
        const PIXEL: i64 = rasterizer::STEPS_PER_PIXEL;
        let Some(triangle) = rasterizer::Triangle::new(corners) else {
            return Vec::new();
        };
        let [columns, rows] = triangle.pixels(width.into(), height.into());
        let middle = |pixel: usize| pixel as i64 * PIXEL + PIXEL / 2;
        rows.flat_map(|y| columns.clone().map(move |x| (x, y)))
            .filter(|&(x, y)| triangle.owns(triangle.edge_values(middle(x), middle(y))))
            .collect()
    }

    /// The part of the light that glass or water reflects. `cos` belongs to the angle between the
    /// ray and the normal, and `ratio` is the refractive index outside divided by the one inside.
    #[pyfunction]
    fn fresnel(cos: f64, ratio: f64) -> PyResult<f64> {
        require((0.0..=1.0).contains(&cos), "cos must be from 0 to 1")?;
        require(ratio > 0.0, "ratio must be more than 0")?;
        Ok(path_tracing::fresnel(cos, ratio))
    }
}
