use crate::convert::{Table, grid, invalid, require};
use algorithms::images::{edges, filters, jpeg, picture};
use pyo3::prelude::*;

/// Digital pictures. Gray pictures are lists of rows with values from 0 to 255. Pictures with colors
/// are bytes: red, green and blue of each pixel, row by row from the top.
#[pymodule]
pub mod images {
    use super::*;

    /// The bytes of a JPEG file. `quality` goes from 1 to 100. With `full_color`, the colors keep all
    /// of their pixels, and the file gets larger.
    #[pyfunction]
    #[pyo3(signature = (rgb, width, height, quality=75, full_color=false))]
    fn encode_jpeg(
        rgb: &[u8],
        width: usize,
        height: usize,
        quality: u8,
        full_color: bool,
    ) -> PyResult<Vec<u8>> {
        let detail = if full_color {
            jpeg::ColorDetail::Full
        } else {
            jpeg::ColorDetail::Quarter
        };
        jpeg::encode(rgb, width, height, quality, detail).map_err(invalid)
    }

    /// How similar two pictures are, in decibels (PSNR). More is better.
    #[pyfunction]
    fn similarity(a: &[u8], b: &[u8]) -> PyResult<f64> {
        require(a.len() == b.len(), "the pictures must have the same size")?;
        Ok(jpeg::similarity(a, b))
    }

    /// Smooths a gray picture with a bell curve that is `sigma` pixels wide.
    #[pyfunction]
    #[pyo3(signature = (image, sigma=1.0))]
    fn blur(image: Table, sigma: f32) -> PyResult<Vec<Vec<f32>>> {
        let width = width(&image)?;
        positive(sigma)?;
        let line = filters::gaussian_line(sigma);
        let smooth = filters::filter_twice(&image.pixels(), width, &line);
        Ok(grid(&smooth, width))
    }

    /// Each pixel becomes the middle one of its neighbors, which removes single wrong pixels.
    #[pyfunction]
    #[pyo3(signature = (image, radius=1))]
    fn median(image: Table, radius: u8) -> PyResult<Vec<Vec<f32>>> {
        let width = width(&image)?;
        let result = filters::median(&image.pixels(), width, radius.into());
        Ok(grid(&result, width))
    }

    /// Which pixels of a gray picture are on an edge (Canny). `low` and `high` are the thresholds
    /// for the change of brightness per pixel.
    #[pyfunction]
    #[pyo3(signature = (image, sigma=1.4, low=10.0, high=30.0))]
    fn find_edges(image: Table, sigma: f32, low: f32, high: f32) -> PyResult<Vec<Vec<bool>>> {
        let width = width(&image)?;
        positive(sigma)?;
        let edges = edges::find_edges(&image.pixels(), width, sigma, low, high);
        let edges: Vec<_> = edges.into_iter().map(edges::Edge::is_edge).collect();
        Ok(grid(&edges, width))
    }

    /// A picture for tests: a lighthouse at sunset, as red, green and blue bytes.
    #[pyfunction]
    fn lighthouse(width: u16, height: u16) -> PyResult<Vec<u8>> {
        require(width > 0 && height > 0, "the picture needs pixels")?;
        Ok(picture::lighthouse(width.into(), height.into()))
    }

    fn width(image: &Table) -> PyResult<usize> {
        require(!image.data.is_empty(), "the picture needs pixels")?;
        Ok(image.columns)
    }

    /// The kernel of the blur grows with `sigma`, so there is an upper limit.
    fn positive(sigma: f32) -> PyResult<()> {
        let valid = sigma > 0.0 && sigma <= 1000.0;
        require(valid, "sigma must be more than 0 and at most 1000")
    }
}
