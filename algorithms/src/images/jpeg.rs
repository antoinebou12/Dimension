//! A JPEG encoder: keep what the eye sees, and round off the rest.
//!
//! The image becomes brightness and two color channels, because the eye sees colors less sharp.
//! Each block of 8 × 8 pixels becomes a sum of 64 cosine patterns. The fine patterns are rounded
//! more, and most of them become zero. Runs of zeros and Huffman codes then make the block short.
//! The work grows with the number of pixels.
//!
//! This is the baseline process of ITU-T T.81 (1992), with the example tables of its annex K, in a
//! JFIF file that every browser can open. Wallace, *The JPEG Still Picture Compression Standard*,
//! 1991.

use std::fmt;

/// Side of a block in pixels.
const SIDE: usize = 8;

/// How much detail the two color channels keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorDetail {
    /// One color for each pixel, also called 4:4:4.
    Full,
    /// One color for 2 × 2 pixels, also called 4:2:0. This halves the number of values.
    #[default]
    Quarter,
}

/// Why an image cannot become a JPEG file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    /// Width and height must be from 1 to 65 535.
    Size {
        /// The width that was asked for.
        width: usize,
        /// The height that was asked for.
        height: usize,
    },
    /// There must be 3 bytes for each pixel.
    Length {
        /// The number of bytes for this size.
        expected: usize,
        /// The number of bytes that came.
        found: usize,
    },
    /// The quality must be from 1 to 100.
    Quality(u8),
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size { width, height } => {
                write!(f, "a JPEG file cannot hold {width} × {height} pixels")
            }
            Self::Length { expected, found } => {
                write!(f, "expected {expected} bytes for the pixels, got {found}")
            }
            Self::Quality(quality) => write!(f, "quality must be from 1 to 100, got {quality}"),
        }
    }
}

impl std::error::Error for EncodeError {}

/// Splits a color into brightness (Y) and the distances to blue (Cb) and red (Cr), 0 to 255.
#[inline]
#[must_use]
pub fn to_ycbcr(rgb: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = rgb.map(f32::from);
    [
        0.299 * r + 0.587 * g + 0.114 * b,
        128.0 - 0.168_735_9 * r - 0.331_264_1 * g + 0.5 * b,
        128.0 + 0.5 * r - 0.418_687_6 * g - 0.081_312_4 * b,
    ]
}

/// The way back from [`to_ycbcr`].
#[inline]
#[must_use]
pub fn to_rgb([y, cb, cr]: [f32; 3]) -> [u8; 3] {
    let (blue, red) = (cb - 128.0, cr - 128.0);
    // `as` cuts off everything below 0 and above 255.
    [
        y + 1.402 * red,
        y - 0.344_136_3 * blue - 0.714_136_3 * red,
        y + 1.772 * blue,
    ]
    .map(|v| (v + 0.5) as u8)
}

/// Halves the detail of a channel, or more: the average of each square of `factor` × `factor`.
///
/// # Panics
///
/// If `factor` or `width` is 0.
#[must_use]
pub fn shrink(plane: &[f32], width: usize, factor: usize) -> Vec<f32> {
    let small = width.div_ceil(factor);
    let mut sums = vec![(0.0, 0.0); small * (plane.len() / width).div_ceil(factor)];
    for (i, value) in plane.iter().enumerate() {
        let sum = &mut sums[i / width / factor * small + i % width / factor];
        *sum = (sum.0 + value, sum.1 + 1.0);
    }
    sums.iter().map(|(sum, count)| sum / count).collect()
}

/// `BASIS[u][x]` is the value of the cosine wave number `u` at pixel `x`.
///
/// Wave `u` makes `u` half turns over the 8 pixels. All waves have length 1 as vectors, and any two
/// of them are at a right angle.
const BASIS: [[f32; SIDE]; SIDE] = {
    /// cos(k π / 16) for k from 0 to 8.
    const COS: [f32; 9] = [
        1.0,
        0.980_785_25,
        0.923_879_5,
        0.831_469_6,
        0.707_106_77,
        0.555_570_24,
        0.382_683_43,
        0.195_090_32,
        0.0,
    ];
    let mut basis = [[0.0; SIDE]; SIDE];
    let mut u = 0;
    while u < SIDE {
        let size = if u == 0 { 0.5 * COS[4] } else { 0.5 };
        let mut x = 0;
        while x < SIDE {
            // The other three quarters of the circle repeat the first one.
            let angle = (2 * x + 1) * u % 32;
            let angle = if angle > 16 { 32 - angle } else { angle };
            basis[u][x] = if angle > 8 {
                -size * COS[16 - angle]
            } else {
                size * COS[angle]
            };
            x += 1;
        }
        u += 1;
    }
    basis
};

/// Multiplies all rows and then all columns with a table of weights.
#[inline]
fn transform(block: &[f32; 64], weight: impl Fn(usize, usize) -> f32) -> [f32; 64] {
    // Each pass handles the rows and also turns rows into columns. Two passes undo the turn.
    let pass = |input: &[f32; 64]| {
        let mut out = [0.0; 64];
        for (i, value) in out.iter_mut().enumerate() {
            let line = &input[i % SIDE * SIDE..][..SIDE];
            *value = (0..SIDE).map(|k| line[k] * weight(i / SIDE, k)).sum();
        }
        out
    };
    pass(&pass(block))
}

/// The discrete cosine transform: how much of each of the 64 patterns is in a block.
///
/// Number `8 v + u` belongs to the pattern with `u` half turns to the right and `v` down. The first
/// one is 8 times the average.
///
/// # Examples
///
/// ```
/// let coefficients = algorithms::images::jpeg::dct(&[10.0; 64]);
/// assert!((coefficients[0] - 80.0).abs() < 1e-4);
/// assert!(coefficients[1..].iter().all(|c| c.abs() < 1e-4));
/// ```
#[must_use]
pub fn dct(block: &[f32; 64]) -> [f32; 64] {
    transform(block, |u, x| BASIS[u][x])
}

/// Adds up the 64 patterns again.
#[must_use]
pub fn inverse_dct(coefficients: &[f32; 64]) -> [f32; 64] {
    transform(coefficients, |x, u| BASIS[u][x])
}

/// The steps for rounding at quality 50, for brightness and for color (annex K.1).
///
/// Large steps are for fine patterns, which the eye hardly sees.
#[rustfmt::skip]
const STEPS: [[u16; 64]; 2] = [
    [
        16, 11, 10, 16,  24,  40,  51,  61,
        12, 12, 14, 19,  26,  58,  60,  55,
        14, 13, 16, 24,  40,  57,  69,  56,
        14, 17, 22, 29,  51,  87,  80,  62,
        18, 22, 37, 56,  68, 109, 103,  77,
        24, 35, 55, 64,  81, 104, 113,  92,
        49, 64, 78, 87, 103, 121, 120, 101,
        72, 92, 95, 98, 112, 100, 103,  99,
    ],
    [
        17, 18, 24, 47, 99, 99, 99, 99,
        18, 21, 26, 66, 99, 99, 99, 99,
        24, 26, 56, 99, 99, 99, 99, 99,
        47, 66, 99, 99, 99, 99, 99, 99,
        99, 99, 99, 99, 99, 99, 99, 99,
        99, 99, 99, 99, 99, 99, 99, 99,
        99, 99, 99, 99, 99, 99, 99, 99,
        99, 99, 99, 99, 99, 99, 99, 99,
    ],
];

/// The steps for a quality from 1 to 100: the table for brightness, then the one for color.
///
/// The standard leaves the quality open. This is the rule of the Independent JPEG Group, which most
/// programs follow. Quality 100 has steps of 1, which still rounds a little.
#[must_use]
pub fn quantization_tables(quality: u8) -> [[u8; 64]; 2] {
    let quality = u16::from(quality.clamp(1, 100));
    let percent = if quality < 50 {
        5000 / quality
    } else {
        200 - 2 * quality
    };
    STEPS.map(|table| {
        table.map(|step| ((u32::from(step) * u32::from(percent) + 50) / 100).clamp(1, 255) as u8)
    })
}

/// Divides each coefficient by its step and rounds. Here the details get lost.
#[inline]
#[must_use]
pub fn quantize(coefficients: &[f32; 64], steps: &[u8; 64]) -> [i16; 64] {
    std::array::from_fn(|i| (coefficients[i] / f32::from(steps[i])).round() as i16)
}

/// The order from coarse to fine patterns, along the diagonals of the block.
///
/// It puts the zeros next to each other, because they are mostly among the fine patterns.
#[rustfmt::skip]
pub const ZIGZAG: [usize; 64] = [
     0,  1,  8, 16,  9,  2,  3, 10, 17, 24, 32, 25, 18, 11,  4,  5,
    12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13,  6,  7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51,
    58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// Some zeros and the number after them.
///
/// The file has a Huffman code for the pair "zeros and size", and then the plain bits of the number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Symbol {
    /// How many zeros come first, from 0 to 15.
    pub zeros: u8,
    /// The number after them. It is 0 only in [`Symbol::END`] and [`Symbol::ZEROS`].
    pub value: i16,
}

impl Symbol {
    /// Only zeros follow in this block.
    pub const END: Self = Self { zeros: 0, value: 0 };
    /// Sixteen zeros in a row, for runs that are longer than 15.
    pub const ZEROS: Self = Self {
        zeros: 15,
        value: 0,
    };

    /// How many plain bits the number needs.
    #[inline]
    #[must_use]
    pub fn size(self) -> u32 {
        u16::BITS - self.value.unsigned_abs().leading_zeros()
    }

    /// The byte that gets a Huffman code: the zeros in the upper half and the size in the lower one.
    #[inline]
    #[must_use]
    pub fn byte(self) -> u8 {
        (self.zeros << 4) | self.size() as u8
    }

    /// The plain bits. Negative numbers have all bits flipped, so they start with a 0.
    #[inline]
    #[must_use]
    pub fn bits(self) -> u16 {
        let shifted = self.value - i16::from(self.value < 0);
        shifted as u16 & ((1_u32 << self.size()) - 1) as u16
    }
}

/// Calls `visit` for each run of zeros in a block, in zigzag order and without the first number.
///
/// The first number is the average of the block. The file stores its difference to the average of
/// the block before, as a symbol without zeros.
pub fn run_lengths(levels: &[i16; 64], mut visit: impl FnMut(Symbol)) {
    let mut zeros = 0;
    for &i in &ZIGZAG[1..] {
        let value = levels[i];
        if value == 0 {
            zeros += 1;
            continue;
        }
        while zeros > 15 {
            visit(Symbol::ZEROS);
            zeros -= 16;
        }
        visit(Symbol { zeros, value });
        zeros = 0;
    }
    if zeros > 0 {
        visit(Symbol::END);
    }
}

/// A Huffman table as the file stores it: how many codes have 1 to 16 bits, and their symbols.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeLengths {
    /// Number of codes with each length.
    pub counts: [u8; 16],
    /// The symbols, from short to long codes.
    pub symbols: &'static [u8],
}

/// Codes for the first number of a block, for brightness and for color (annex K.3.1).
pub const AVERAGE_CODES: [CodeLengths; 2] = [
    CodeLengths {
        counts: [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
        symbols: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    },
    CodeLengths {
        counts: [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0],
        symbols: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    },
];

/// Codes for all other numbers, for brightness and for color (annex K.3.2).
#[rustfmt::skip]
pub const DETAIL_CODES: [CodeLengths; 2] = [
    CodeLengths {
        counts: [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 125],
        symbols: &[
            0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51,
            0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1,
            0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18,
            0x19, 0x1a, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39,
            0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57,
            0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75,
            0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92,
            0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7,
            0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3,
            0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8,
            0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2,
            0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
        ],
    },
    CodeLengths {
        counts: [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 119],
        symbols: &[
            0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07,
            0x61, 0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09,
            0x23, 0x33, 0x52, 0xf0, 0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25,
            0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38,
            0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56,
            0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74,
            0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
            0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5,
            0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba,
            0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6,
            0xd7, 0xd8, 0xd9, 0xda, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2,
            0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
        ],
    },
];

impl CodeLengths {
    /// The code of each symbol and its number of bits, which is 0 for symbols without a code.
    ///
    /// The lengths are enough to know the codes: count up, and add a 0 bit when the length grows.
    #[must_use]
    pub fn codes(&self) -> [(u16, u8); 256] {
        let mut codes = [(0, 0); 256];
        let mut symbols = self.symbols.iter();
        let mut next = 0_u32;
        for (length, &count) in (1..).zip(&self.counts) {
            for &symbol in symbols.by_ref().take(usize::from(count)) {
                codes[usize::from(symbol)] = (next as u16, length);
                next += 1;
            }
            next <<= 1;
        }
        codes
    }
}

/// Collects bits into bytes, from the highest bit to the lowest one.
struct BitWriter {
    bytes: Vec<u8>,
    buffer: u32,
    count: u32,
}

impl BitWriter {
    fn write(&mut self, bits: u16, count: u32) {
        self.buffer = (self.buffer << count) | u32::from(bits);
        self.count += count;
        while self.count >= 8 {
            self.count -= 8;
            let byte = (self.buffer >> self.count) as u8;
            self.bytes.push(byte);
            // The byte 255 starts a marker. A zero after it says that it is only data.
            if byte == 0xff {
                self.bytes.push(0);
            }
        }
    }

    fn symbol(&mut self, symbol: Symbol, codes: &[(u16, u8); 256]) {
        let (code, length) = codes[usize::from(symbol.byte())];
        debug_assert!(length > 0, "no code for {symbol:?}");
        self.write(code, u32::from(length));
        self.write(symbol.bits(), symbol.size());
    }

    /// Fills the last byte with ones.
    fn finish(mut self) -> Vec<u8> {
        if self.count > 0 {
            let missing = 8 - self.count;
            self.write((1 << missing) - 1, missing);
        }
        self.bytes
    }
}

/// One channel of the image, and how the file treats it.
struct Channel {
    pixels: Vec<f32>,
    width: usize,
    /// Blocks per unit, across and down. The brightness has 2 if the colors keep a quarter.
    blocks: usize,
    /// 0 for the tables of the brightness and 1 for the ones of the colors.
    tables: usize,
    /// The first number of the block before.
    average: i16,
}

impl Channel {
    /// One block, with 0 in the middle of the range.
    fn block(&self, column: usize, row: usize) -> [f32; 64] {
        let start = (row * self.width + column) * SIDE;
        std::array::from_fn(|i| self.pixels[start + i / SIDE * self.width + i % SIDE] - 128.0)
    }
}

/// Turns red, green and blue bytes, row by row from the top, into the bytes of a JPEG file.
///
/// # Errors
///
/// [`EncodeError`] if the size, the number of bytes or the quality does not fit.
///
/// # Examples
///
/// ```
/// use algorithms::images::jpeg::{ColorDetail, encode};
///
/// let red = [200, 30, 30].repeat(32 * 32);
/// let file = encode(&red, 32, 32, 75, ColorDetail::Quarter)?;
/// // Start and end markers, and much less than the 3072 bytes of the pixels.
/// assert!(file.starts_with(&[0xff, 0xd8]) && file.ends_with(&[0xff, 0xd9]));
/// assert!(file.len() < 700);
/// # Ok::<(), algorithms::images::jpeg::EncodeError>(())
/// ```
pub fn encode(
    rgb: &[u8],
    width: usize,
    height: usize,
    quality: u8,
    detail: ColorDetail,
) -> Result<Vec<u8>, EncodeError> {
    let (Ok(columns @ 1..), Ok(lines @ 1..)) = (u16::try_from(width), u16::try_from(height)) else {
        return Err(EncodeError::Size { width, height });
    };
    let expected = 3 * width * height;
    if rgb.len() != expected {
        let found = rgb.len();
        return Err(EncodeError::Length { expected, found });
    }
    if !(1..=100).contains(&quality) {
        return Err(EncodeError::Quality(quality));
    }
    let factor = match detail {
        ColorDetail::Full => 1,
        ColorDetail::Quarter => 2,
    };
    let steps = quantization_tables(quality);
    let mut channels = split_channels(rgb, width, height, factor);

    let mut file = vec![0xff, 0xd8];
    // JFIF 1.01, without a size in centimeters and without a small preview.
    segment(&mut file, 0xe0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
    for (id, table) in (0..).zip(&steps) {
        let ordered = ZIGZAG.map(|i| table[i]);
        segment(&mut file, 0xdb, &[&[id][..], &ordered].concat());
    }
    let ([h1, h2], [w1, w2]) = (lines.to_be_bytes(), columns.to_be_bytes());
    let blocks = (factor << 4 | factor) as u8;
    #[rustfmt::skip]
    segment(&mut file, 0xc0, &[
        8, h1, h2, w1, w2, 3,
        1, blocks, 0,
        2, 0x11, 1,
        3, 0x11, 1,
    ]);
    for (class, tables) in [(0x00, &AVERAGE_CODES), (0x10, &DETAIL_CODES)] {
        for (id, table) in (class..).zip(tables) {
            let data = [&[id][..], &table.counts, table.symbols].concat();
            segment(&mut file, 0xc4, &data);
        }
    }
    segment(&mut file, 0xda, &[3, 1, 0x00, 2, 0x11, 3, 0x11, 0, 63, 0]);

    let average_codes = AVERAGE_CODES.map(|table| table.codes());
    let detail_codes = DETAIL_CODES.map(|table| table.codes());
    let mut bits = BitWriter {
        bytes: file,
        buffer: 0,
        count: 0,
    };
    // A unit has all blocks of one square of the image: brightness first, then the colors.
    let unit = SIDE * factor;
    for row in 0..height.div_ceil(unit) {
        for column in 0..width.div_ceil(unit) {
            for channel in &mut channels {
                for k in 0..channel.blocks * channel.blocks {
                    let block = channel.block(
                        column * channel.blocks + k % channel.blocks,
                        row * channel.blocks + k / channel.blocks,
                    );
                    let levels = quantize(&dct(&block), &steps[channel.tables]);
                    let change = Symbol {
                        zeros: 0,
                        value: levels[0] - channel.average,
                    };
                    channel.average = levels[0];
                    bits.symbol(change, &average_codes[channel.tables]);
                    run_lengths(&levels, |symbol| {
                        bits.symbol(symbol, &detail_codes[channel.tables]);
                    });
                }
            }
        }
    }
    let mut file = bits.finish();
    file.extend([0xff, 0xd9]);
    Ok(file)
}

/// Adds a part of the file: a marker, the length, and the data.
fn segment(file: &mut Vec<u8>, marker: u8, data: &[u8]) {
    file.extend([0xff, marker]);
    // The length counts its own two bytes. No part here is longer than 200 bytes.
    file.extend((data.len() as u16 + 2).to_be_bytes());
    file.extend(data);
}

/// Splits the image into brightness and colors, with complete blocks at the right and lower edge.
fn split_channels(rgb: &[u8], width: usize, height: usize, factor: usize) -> [Channel; 3] {
    let unit = SIDE * factor;
    let (wide, high) = (width.next_multiple_of(unit), height.next_multiple_of(unit));
    let mut planes = [(); 3].map(|()| Vec::with_capacity(wide * high));
    for y in 0..high {
        for x in 0..wide {
            // The outermost pixels repeat, because a jump would need many patterns.
            let i = 3 * (y.min(height - 1) * width + x.min(width - 1));
            let color = to_ycbcr([rgb[i], rgb[i + 1], rgb[i + 2]]);
            for (plane, value) in planes.iter_mut().zip(color) {
                plane.push(value);
            }
        }
    }
    let [brightness, blue, red] = planes;
    let colors = |plane: Vec<f32>| Channel {
        pixels: if factor == 1 {
            plane
        } else {
            shrink(&plane, wide, factor)
        },
        width: wide / factor,
        blocks: 1,
        tables: 1,
        average: 0,
    };
    [
        Channel {
            pixels: brightness,
            width: wide,
            blocks: factor,
            tables: 0,
            average: 0,
        },
        colors(blue),
        colors(red),
    ]
}

/// How similar two images are, in decibels (PSNR). Equal images give infinity.
///
/// It compares the average square of the differences with the largest possible one. Differences are
/// hard to see from about 40 decibels on.
///
/// # Panics
///
/// If the images have different lengths.
#[must_use]
pub fn similarity(a: &[u8], b: &[u8]) -> f64 {
    assert_eq!(a.len(), b.len(), "the images must have the same size");
    let square = |(a, b): (&u8, &u8)| u64::from(a.abs_diff(*b)).pow(2);
    let sum: u64 = a.iter().zip(b).map(square).sum();
    10.0 * (255.0 * 255.0 * a.len() as f64 / sum as f64).log10()
}
