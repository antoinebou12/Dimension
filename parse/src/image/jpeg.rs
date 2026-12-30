//! JPEG decoder for baseline and progressive files (ITU-T T.81).
//!
//! It goes the way of the encoder in [`algorithms::images::jpeg`] back: Huffman codes, rounding
//! steps, cosine patterns, colors. A progressive file sends the picture several times, each time
//! with more detail, so all blocks stay in memory until the end.

mod bits;
mod pixels;
mod scan;

use super::{check_size, ImageData};
use crate::bytes::{damaged, take};
use crate::error::ParseError;
use algorithms::images::jpeg::{CodeLengths, AVERAGE_CODES, DETAIL_CODES, ZIGZAG};
use bits::{next_marker, Codes};
use pixels::Colors;

/// Encoders write about ten scans. More than this only keeps the computer busy.
const MOST_SCANS: usize = 100;

pub(super) fn decode(file: &[u8]) -> Result<ImageData, ParseError> {
    if !file.starts_with(&[0xff, 0xd8]) {
        return Err(damaged("jpeg: this is not a JPEG file"));
    }
    let mut decoder = Decoder {
        file,
        ..Decoder::default()
    };
    let mut at = 2;
    loop {
        let (marker, start) = next_marker(file, at)?;
        match marker {
            // The end, and markers without content.
            0xd9 => break,
            0x01 | 0xd0..=0xd8 => at = start,
            _ => {
                let length = usize::from(u16::from_be_bytes(take(file, start)?));
                let data = file.get(start + 2..start + length.max(2));
                at = start + length.max(2);
                at = decoder.read_segment(marker, data.ok_or(ParseError::Eof)?, at)?;
            }
        }
    }
    let colors = decoder.colors()?;
    let frame = decoder.frame.ok_or_else(no_frame)?;
    pixels::draw(frame, colors)
}

fn no_frame() -> ParseError {
    damaged("jpeg: the frame header is missing")
}

/// One color channel.
struct Component {
    id: u8,
    /// Blocks in each unit, to the right and down.
    across: usize,
    down: usize,
    table: usize,
    /// The rounding steps, from the time of the first scan.
    steps: Option<[u16; 64]>,
    /// Blocks in each row of `levels`. This includes the ones that fill up the last unit.
    columns: usize,
    levels: Vec<i16>,
}

/// The size of the image and its channels.
struct Frame {
    width: usize,
    height: usize,
    progressive: bool,
    /// The most blocks in a unit, to the right and down.
    most: (usize, usize),
    /// Units to the right and down.
    units: (usize, usize),
    components: Vec<Component>,
}

/// Everything that the file has said so far.
#[derive(Default)]
struct Decoder<'a> {
    file: &'a [u8],
    steps: [Option<[u16; 64]>; 4],
    averages: [Option<Codes>; 4],
    details: [Option<Codes>; 4],
    /// Units between two restart markers, or 0.
    restart: usize,
    frame: Option<Frame>,
    scans: usize,
    is_jfif: bool,
    is_video: bool,
    adobe: Option<u8>,
}

impl Decoder<'_> {
    /// Reads one segment. `at` is the place after it, and the result is where to go on.
    fn read_segment(&mut self, marker: u8, data: &[u8], at: usize) -> Result<usize, ParseError> {
        match marker {
            0xc0..=0xc2 if self.frame.is_none() => {
                self.frame = Some(Frame::new(data, marker == 0xc2, self.file.len())?);
            }
            0xc4 => self.read_codes(data)?,
            0xc3 | 0xc0..=0xcf | 0xdc | 0xde | 0xdf => {
                let what = "jpeg: only baseline and progressive files with Huffman codes work";
                return Err(ParseError::Unsupported(what.to_string()));
            }
            0xda => {
                self.scans += 1;
                if self.scans > MOST_SCANS {
                    return Err(damaged("jpeg: too many scans"));
                }
                return self.read_scan(data, at);
            }
            0xdb => self.read_steps(data)?,
            0xdd => self.restart = u16::from_be_bytes(take(data, 0)?).into(),
            0xe0 => {
                self.is_jfif |= data.starts_with(b"JFIF\0");
                self.is_video |= data.starts_with(b"AVI1\0");
            }
            0xee if data.starts_with(b"Adobe\0") => self.adobe = data.get(11).copied(),
            _ => {}
        }
        Ok(at)
    }

    /// Reads tables with rounding steps (DQT).
    fn read_steps(&mut self, mut data: &[u8]) -> Result<(), ParseError> {
        while let [head, rest @ ..] = data {
            let wide = match head >> 4 {
                0 => 1,
                1 => 2,
                _ => return Err(damaged("jpeg: unknown rounding steps")),
            };
            let bytes = rest.get(..64 * wide).ok_or(ParseError::Eof)?;
            let mut steps = [0; 64];
            for (&place, step) in ZIGZAG.iter().zip(bytes.chunks_exact(wide)) {
                steps[place] = step.iter().fold(0, |v, &b| (v << 8) | u16::from(b));
            }
            let table = self.steps.get_mut(usize::from(head & 15));
            *table.ok_or_else(|| damaged("jpeg: unknown table"))? = Some(steps);
            data = &rest[64 * wide..];
        }
        Ok(())
    }

    /// Reads tables with Huffman codes (DHT).
    fn read_codes(&mut self, mut data: &[u8]) -> Result<(), ParseError> {
        while let [head, rest @ ..] = data {
            let counts: [u8; 16] = take(rest, 0)?;
            let size = counts.iter().map(|&n| usize::from(n)).sum::<usize>();
            let symbols = rest.get(16..16 + size).ok_or(ParseError::Eof)?;
            let tables = match head >> 4 {
                0 => &mut self.averages,
                1 => &mut self.details,
                _ => return Err(damaged("jpeg: unknown kind of codes")),
            };
            let table = tables.get_mut(usize::from(head & 15));
            *table.ok_or_else(|| damaged("jpeg: unknown table"))? =
                Some(Codes::new(&counts, symbols)?);
            data = &rest[16 + size..];
        }
        Ok(())
    }

    /// Frames of a video leave out the tables and mean the example tables of the standard.
    fn add_video_codes(&mut self) -> Result<(), ParseError> {
        let fill = |tables: &mut [Option<Codes>; 4], codes: &[CodeLengths; 2]| {
            for (table, codes) in tables.iter_mut().zip(codes) {
                if table.is_none() {
                    *table = Some(Codes::new(&codes.counts, codes.symbols)?);
                }
            }
            Ok(())
        };
        fill(&mut self.averages, &AVERAGE_CODES)?;
        fill(&mut self.details, &DETAIL_CODES)
    }

    /// Finds out what the channels mean. The file says it only indirectly.
    fn colors(&self) -> Result<Colors, ParseError> {
        let components = &self.frame.as_ref().ok_or_else(no_frame)?.components;
        let ids: Vec<u8> = components.iter().map(|c| c.id).collect();
        Ok(match (&ids[..], self.adobe) {
            ([_], _) => Colors::Gray,
            ([1, 34, 35] | [b'r', b'g', b'b'], _) => {
                let what = "jpeg: colors with a wide range";
                return Err(ParseError::Unsupported(what.to_string()));
            }
            (b"RGB", _) => Colors::Rgb,
            ([1, 2, 3], _) => Colors::YCbCr,
            ([_, _, _], Some(0)) if !self.is_jfif => Colors::Rgb,
            ([_, _, _], _) => Colors::YCbCr,
            (_, None | Some(0)) => Colors::Cmyk,
            _ => Colors::Ycck,
        })
    }
}

impl Frame {
    fn new(data: &[u8], progressive: bool, file_size: usize) -> Result<Self, ParseError> {
        let [precision, h1, h0, w1, w0, count] = take(data, 0)?;
        let width = usize::from(u16::from_be_bytes([w1, w0]));
        let height = usize::from(u16::from_be_bytes([h1, h0]));
        if precision != 8 || !matches!(count, 1 | 3 | 4) || height == 0 {
            let what = "jpeg: only 8 bits, 1, 3 or 4 channels and a known height work";
            return Err(ParseError::Unsupported(what.to_string()));
        }
        check_size(width, height)?;
        let parts = data.get(6..6 + 3 * usize::from(count));
        let mut components = Vec::new();
        for &[id, size, table] in parts.ok_or(ParseError::Eof)?.as_chunks().0 {
            let (across, down) = (usize::from(size >> 4), usize::from(size & 15));
            if !(1..=4).contains(&across) || !(1..=4).contains(&down) {
                return Err(damaged("jpeg: wrong size of a channel"));
            }
            components.push(Component {
                id,
                across,
                down,
                table: table.into(),
                steps: None,
                columns: 0,
                levels: Vec::new(),
            });
        }

        let most = components.iter().fold((1, 1), |(across, down), c| {
            (c.across.max(across), c.down.max(down))
        });
        let units = (width.div_ceil(8 * most.0), height.div_ceil(8 * most.1));
        let blocks = |c: &Component| c.across * c.down * units.0 * units.1;
        if components
            .iter()
            .any(|c| most.0 % c.across != 0 || most.1 % c.down != 0)
        {
            let what = "jpeg: channels with an uneven size";
            return Err(ParseError::Unsupported(what.to_string()));
        }
        // Each block needs at least one bit.
        if components.iter().map(blocks).sum::<usize>() / 8 > file_size {
            return Err(damaged("jpeg: too little data for this size"));
        }
        for component in &mut components {
            component.columns = units.0 * component.across;
            component.levels = vec![0; 64 * blocks(component)];
        }
        Ok(Self {
            width,
            height,
            progressive,
            most,
            units,
            components,
        })
    }
}
