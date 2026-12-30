//! Reads PNG and JPEG, and writes PNG.
//!
//! Returns raw RGBA u8 pixels (row-major). An image may have up to 16384 × 16384 pixels.

mod hdr;
mod jpeg;
mod png;

use crate::error::ParseError;
use mathlib::Cube;

/// Decoded image: width, height, RGBA pixels (row-major).
#[derive(Clone, Debug)]
pub struct ImageData {
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// RGBA pixels, row-major, 4 bytes per pixel.
    pub data: Vec<u8>,
}

impl ImageData {
    /// Converts to mathlib Cube (height, width, 4) for channel-wise ops.
    pub fn to_cube(&self) -> Cube<f32> {
        let mut cube = Cube::with_dimensions(self.height, self.width, 4);
        let data = cube.data_mut();
        for (i, &b) in self.data.iter().enumerate() {
            data[i] = b as f32 / 255.0;
        }
        cube
    }

    /// The picture as a PNG file with 8 bits per channel.
    ///
    /// ```
    /// use parse::image::{ImageData, parse_png};
    ///
    /// let data = [[255, 0, 0, 255], [0, 0, 255, 128]].concat();
    /// let picture = ImageData { width: 2, height: 1, data };
    /// assert_eq!(parse_png(&picture.to_png())?.data, picture.data);
    /// # Ok::<(), parse::ParseError>(())
    /// ```
    ///
    /// # Panics
    ///
    /// If there are no pixels, or if `data` does not have 4 bytes for each one.
    #[must_use]
    pub fn to_png(&self) -> Vec<u8> {
        png::encode(self)
    }
}

/// Parses PNG from bytes.
///
/// Returns RGBA 8bpc. All pixel formats of PNG work, also interlaced ones. Of 16 bits per channel
/// the upper 8 stay.
///
/// # Errors
///
/// Returns [`ParseError`](crate::ParseError) on invalid PNG.
pub fn parse_png(data: &[u8]) -> Result<ImageData, ParseError> {
    png::decode(data)
}

/// Parses JPEG from bytes.
///
/// Returns RGBA 8bpc. Grayscale, YCbCr and CMYK are converted to RGBA. Baseline and progressive
/// files work.
///
/// # Errors
///
/// Returns [`ParseError`](crate::ParseError) on invalid JPEG, and on the rare kinds of JPEG that
/// browsers cannot show either: lossless, arithmetic coding, 12 bits.
pub fn parse_jpeg(data: &[u8]) -> Result<ImageData, ParseError> {
    jpeg::decode(data)
}

/// A picture with real amounts of light, which can be far above 1.
#[derive(Clone, Debug)]
pub struct HdrImage {
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// Red, green and blue of each pixel, row by row from the top.
    pub rgb: Vec<f32>,
}

/// Joins two JPEG files to a picture with real amounts of light. Together they are about 15 times
/// smaller than a `.hdr` file.
///
/// The second file is gray and can be smaller. Its brightness `b` from 0 to 1 says that the light is
/// `2^(16·b)` times as strong as the color in the first file.
///
/// # Errors
///
/// Returns [`ParseError`](crate::ParseError) if one of the files is no JPEG.
pub fn parse_jpeg_with_range(picture: &[u8], range: &[u8]) -> Result<HdrImage, ParseError> {
    hdr::join(picture, range)
}

/// The most pixels of an image: 16384 × 16384, which take 1 GiB of memory.
const MOST_PIXELS: usize = 1 << 28;

/// Tests a size from the header of a file before anybody takes memory for it.
fn check_size(width: usize, height: usize) -> Result<(), ParseError> {
    if width == 0 || height == 0 {
        return Err(crate::bytes::damaged("image: the size is 0"));
    }
    // One side alone may not be too long either, so that the bits of a row fit into 32 bits.
    if width.max(height) > MOST_PIXELS >> 4 || width > MOST_PIXELS / height {
        let what = format!("image: {width} × {height} pixels are too many");
        return Err(ParseError::Unsupported(what));
    }
    Ok(())
}
