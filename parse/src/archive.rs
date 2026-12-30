//! ZIP and TAR archive parsers.
//!
//! List entries and read file contents.

mod tar;
mod zip;

use crate::error::ParseError;

/// ZIP archive entry metadata.
#[derive(Clone, Debug)]
pub struct ZipEntry {
    /// Entry path/name.
    pub name: String,
    /// Uncompressed size if known.
    pub size: Option<u64>,
    /// True if directory.
    pub is_dir: bool,
}

/// Lists ZIP entries without extracting.
///
/// # Errors
///
/// Returns [`ParseError`](crate::ParseError) on invalid ZIP.
pub fn list_zip(data: &[u8]) -> Result<Vec<ZipEntry>, ParseError> {
    let entries = zip::entries(data)?.into_iter().map(|entry| ZipEntry {
        size: (entry.size > 0).then_some(entry.size as u64),
        is_dir: entry.is_dir(),
        name: entry.name,
    });
    Ok(entries.collect())
}

/// Reads a file from ZIP by name.
///
/// The file may be stored or deflated, which are the two methods that nearly all archives use. It
/// may have up to 1 GiB when unpacked.
///
/// # Errors
///
/// Returns [`ParseError`](crate::ParseError) on invalid ZIP or missing file, and if the file is
/// encrypted or packed in another way.
pub fn read_zip_file(data: &[u8], name: &str) -> Result<Vec<u8>, ParseError> {
    let entries = zip::entries(data)?;
    // An archive may have a new version of a file behind the old one.
    let entry = entries.iter().rfind(|entry| entry.name == name);
    entry.ok_or_else(|| not_found(name))?.unpack(data)
}

/// TAR archive entry metadata.
#[derive(Clone, Debug)]
pub struct TarEntry {
    /// Entry path/name.
    pub name: String,
    /// File size.
    pub size: u64,
    /// True if directory.
    pub is_dir: bool,
}

/// Lists TAR entries without extracting.
///
/// # Errors
///
/// Returns [`ParseError`](crate::ParseError) on invalid TAR.
pub fn list_tar(data: &[u8]) -> Result<Vec<TarEntry>, ParseError> {
    let entries = tar::entries(data)?.into_iter().map(|entry| TarEntry {
        name: entry.name,
        size: entry.size as u64,
        is_dir: entry.is_dir,
    });
    Ok(entries.collect())
}

/// Reads a file from TAR by name.
///
/// # Errors
///
/// Returns [`ParseError`](crate::ParseError) on invalid TAR or missing file, and if the archive has
/// left out the gaps of the file (GNU sparse).
pub fn read_tar_file(data: &[u8], name: &str) -> Result<Vec<u8>, ParseError> {
    let entries = tar::entries(data)?;
    let entry = entries.iter().find(|entry| entry.name == name);
    entry.ok_or_else(|| not_found(name))?.read()
}

fn not_found(name: &str) -> ParseError {
    ParseError::Io(format!("file not found: {}", name))
}
