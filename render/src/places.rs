//! Real places as light and background, from photos of all directions.

use algorithms::rendering::sky::Sky;

use crate::error::RenderError;

/// The sky from a panorama as JPEG, and a gray JPEG that says how bright each part really is, see
/// [`parse::image::parse_jpeg_with_range`].
///
/// # Errors
/// Fails if one of the pictures is damaged.
pub fn sky_from_photo(picture: &[u8], range: &[u8]) -> Result<Sky, RenderError> {
    let error = |e: &dyn std::fmt::Display| RenderError::Sky(e.to_string());
    let image = parse::image::parse_jpeg_with_range(picture, range).map_err(|e| error(&e))?;
    Sky::new(image.width, image.height, image.rgb).map_err(|e| error(&e))
}

/// The sky from a Radiance `.hdr` file.
///
/// # Errors
/// Fails if the file is damaged.
pub fn sky_from_hdr(file: &[u8]) -> Result<Sky, RenderError> {
    Sky::read_hdr(file).map_err(|e| RenderError::Sky(e.to_string()))
}

/// Names of the places in [`place`]. The web pages load the same photos over the network.
pub const PLACES: [&str; 3] = ["hills", "venice", "studio"];

/// One of the [`PLACES`]. The photos are by Greg Zaal and Sergej Majboroda from Poly Haven (CC0).
///
/// # Errors
/// Fails if there is no place with this name.
#[cfg(not(target_arch = "wasm32"))]
pub fn place(name: &str) -> Result<Sky, RenderError> {
    macro_rules! photo {
        ($name:literal) => {
            sky_from_photo(
                include_bytes!(concat!("../demo/wasm-demo/photos/", $name, ".jpg")),
                include_bytes!(concat!("../demo/wasm-demo/photos/", $name, "-range.jpg")),
            )
        };
    }
    match name {
        "hills" => photo!("hills"),
        "venice" => photo!("venice"),
        "studio" => photo!("studio"),
        _ => Err(RenderError::Sky(format!("no place has the name {name}"))),
    }
}
