//! QR codes: text as black and white squares that survive scratches.
//!
//! [`encode_qr`] writes bytes into the two smallest sizes, 21 and 25 squares wide, with the two
//! lower strengths. These sizes have a single block of [Reed-Solomon](rs_encode) repair bytes, so
//! every step stays visible. [`decode_qr`] gets nothing but the squares: it reads the strength and
//! the mask from the format bits, collects the bytes, repairs them and returns the text.
//!
//! Sources: ISO/IEC 18004, *QR Code bar code symbology specification*; I. S. Reed and G. Solomon,
//! *Polynomial Codes Over Certain Finite Fields*, 1960; J. L. Massey, *Shift-Register Synthesis and
//! BCH Decoding*, 1969; G. D. Forney, *On Decoding BCH Codes*, 1965.

use std::error::Error;
use std::fmt;

/// Why a QR code could not be written or read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QrError {
    /// The bytes do not fit into the largest size of this module.
    TooLong {
        /// Number of bytes of the text.
        bytes: usize,
        /// Number of bytes that fit.
        most: usize,
    },
    /// Both copies of the format bits have more than three wrong bits.
    Format,
    /// More bytes are wrong than the repair bytes can fix.
    TooDamaged,
    /// The bytes are fine, but this module cannot read what they say: another strength or alphabet.
    Unsupported,
    /// The picture is neither 21 nor 25 squares wide.
    Size(usize),
}

impl fmt::Display for QrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong { bytes, most } => {
                write!(f, "the text has {bytes} bytes, and at most {most} fit")
            }
            Self::Format => f.write_str("the format bits are not readable"),
            Self::TooDamaged => f.write_str("too many bytes are damaged"),
            Self::Unsupported => f.write_str("this kind of QR code is not supported"),
            Self::Size(n) => write!(f, "a QR code of {n} squares is not supported"),
        }
    }
}

impl Error for QrError {}

/// How much of the code is spent on repair bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EcLevel {
    /// Low, for up to about 7 % damage.
    L,
    /// Medium, for up to about 15 % damage.
    M,
}

impl EcLevel {
    /// The two bits that stand for this strength in the format bits.
    #[must_use]
    pub const fn format_bits(self) -> u32 {
        match self {
            Self::L => 0b01,
            Self::M => 0b00,
        }
    }
}

/// Arithmetic with bytes in which every division works out. A sum is an XOR.
///
/// The mathematical name is GF(256), here with the polynomial `x^8 + x^4 + x^3 + x^2 + 1`.
#[derive(Debug, Clone)]
pub struct Gf256 {
    exp: [u8; 512],
    log: [u8; 256],
}

impl Default for Gf256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Gf256 {
    /// Tables of the powers of 2 and of their exponents. Products become sums of exponents.
    #[must_use]
    pub fn new() -> Self {
        let mut exp = [0u8; 512];
        let mut log = [0u8; 256];
        let mut v = 1u16;
        for i in 0..255usize {
            exp[i] = v as u8;
            exp[i + 255] = v as u8;
            log[v as usize] = i as u8;
            v <<= 1;
            if v & 0x100 != 0 {
                v ^= 0x11d;
            }
        }
        Self { exp, log }
    }

    /// The product of two bytes.
    #[must_use]
    #[inline]
    pub fn mul(&self, a: u8, b: u8) -> u8 {
        if a == 0 || b == 0 {
            0
        } else {
            self.exp[self.log[a as usize] as usize + self.log[b as usize] as usize]
        }
    }

    /// The power `2^power`. It repeats after 255 steps and goes through every byte but 0.
    #[must_use]
    #[inline]
    pub fn pow_alpha(&self, power: usize) -> u8 {
        self.exp[power % 255]
    }

    /// The byte whose product with `a` is 1, or 0 if `a` is 0.
    #[must_use]
    #[inline]
    pub fn inv(&self, a: u8) -> u8 {
        if a == 0 {
            0
        } else {
            self.exp[255 - self.log[a as usize] as usize]
        }
    }

    /// The quotient `a / b`, or 0 if `b` is 0.
    #[must_use]
    #[inline]
    pub fn div(&self, a: u8, b: u8) -> u8 {
        if a == 0 || b == 0 {
            0
        } else {
            self.exp[self.log[a as usize] as usize + 255 - self.log[b as usize] as usize]
        }
    }

    /// The exponent `n` with `2^n = a`, for any byte but 0.
    #[must_use]
    #[inline]
    pub fn log_alpha(&self, a: u8) -> u8 {
        self.log[a as usize]
    }
}

/// The polynomial that is zero at the first `ec_len` powers of 2, highest power first.
#[must_use]
pub fn rs_generator(gf: &Gf256, ec_len: usize) -> Vec<u8> {
    let mut poly = vec![1u8];
    for i in 0..ec_len {
        let root = gf.pow_alpha(i);
        let mut next = vec![0u8; poly.len() + 1];
        for (j, &c) in poly.iter().enumerate() {
            next[j] ^= c;
            next[j + 1] ^= gf.mul(c, root);
        }
        poly = next;
    }
    poly
}

/// The `ec_len` repair bytes for `data`: the rest of a division by [`rs_generator`].
///
/// With them, all bytes together form a polynomial that is zero at the same places.
#[must_use]
pub fn rs_encode(data: &[u8], ec_len: usize) -> Vec<u8> {
    let gf = Gf256::new();
    let poly = rs_generator(&gf, ec_len);
    let mut rem = vec![0u8; ec_len];
    for &byte in data {
        let factor = byte ^ rem[0];
        rem.rotate_left(1);
        rem[ec_len - 1] = 0;
        for j in 0..ec_len {
            rem[j] ^= gf.mul(poly[j + 1], factor);
        }
    }
    rem
}

/// Evaluates polynomial `coeffs` (highest degree first) at `x` using Horner's rule.
fn poly_eval_desc(gf: &Gf256, coeffs: &[u8], x: u8) -> u8 {
    let mut acc = 0u8;
    for &c in coeffs {
        acc = gf.mul(acc, x) ^ c;
    }
    acc
}

/// The `ec_len` checks: values of the polynomial at the powers of 2. All are zero if no byte is
/// wrong.
#[must_use]
pub fn rs_syndromes(codeword: &[u8], ec_len: usize) -> Vec<u8> {
    let gf = Gf256::new();
    (0..ec_len)
        .map(|j| poly_eval_desc(&gf, codeword, gf.pow_alpha(j)))
        .collect()
}

/// What [`rs_decode`] found and repaired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RsDecodeResult {
    /// All bytes after the repair, the text first and then the repair bytes.
    pub codeword: Vec<u8>,
    /// The checks before the repair. All are zero if nothing is wrong.
    pub syndromes: Vec<u8>,
    /// The polynomial whose roots tell which bytes are wrong, lowest power first.
    pub locator: Vec<u8>,
    /// Each wrong byte, with the bits that had to be turned around.
    pub corrections: Vec<(usize, u8)>,
}

/// Finds and repairs up to `most` wrong bytes, which must not be more than `ec_len / 2`.
///
/// A smaller `most` leaves some of the repair bytes for a check: with too much damage, the bytes
/// can come close to another valid code, and then the result would be wrong instead of missing.
///
/// # Errors
///
/// [`QrError::TooDamaged`] if no valid code is close enough.
pub fn rs_decode(codeword: &[u8], ec_len: usize, most: usize) -> Result<RsDecodeResult, QrError> {
    let gf = Gf256::new();
    let n = codeword.len();
    let syndromes = rs_syndromes(codeword, ec_len);
    if syndromes.iter().all(|&s| s == 0) {
        return Ok(RsDecodeResult {
            codeword: codeword.to_vec(),
            syndromes,
            locator: vec![1],
            corrections: Vec::new(),
        });
    }

    // Berlekamp and Massey: the shortest rule that continues the row of checks.
    let mut lambda = vec![1u8];
    let mut prev = vec![1u8];
    let mut l_reg = 0usize;
    let mut m_shift = 1usize;
    let mut b_last = 1u8;

    for i in 0..ec_len {
        let mut d = syndromes[i];
        for j in 1..=l_reg {
            if j < lambda.len() {
                d ^= gf.mul(lambda[j], syndromes[i - j]);
            }
        }
        if d == 0 {
            m_shift += 1;
        } else {
            let t = lambda.clone();
            let coef = gf.div(d, b_last);
            if lambda.len() < prev.len() + m_shift {
                lambda.resize(prev.len() + m_shift, 0);
            }
            for (j, &pj) in prev.iter().enumerate() {
                lambda[j + m_shift] ^= gf.mul(coef, pj);
            }
            if 2 * l_reg <= i {
                l_reg = i + 1 - l_reg;
                prev = t;
                b_last = d;
                m_shift = 1;
            } else {
                m_shift += 1;
            }
        }
    }

    while lambda.len() > 1 && *lambda.last().unwrap() == 0 {
        lambda.pop();
    }
    let num_errors = lambda.len() - 1;
    if num_errors > most.min(ec_len / 2) || num_errors == 0 {
        return Err(QrError::TooDamaged);
    }

    // Chien: try all bytes. The roots of the polynomial are the wrong ones.
    let mut positions = Vec::with_capacity(num_errors);
    for idx in 0..n {
        let power = n - 1 - idx;
        let x_inv = gf.inv(gf.pow_alpha(power));
        let mut eval = 0u8;
        let mut x_pow = 1u8;
        for &c in &lambda {
            eval ^= gf.mul(c, x_pow);
            x_pow = gf.mul(x_pow, x_inv);
        }
        if eval == 0 {
            positions.push((idx, power, x_inv));
        }
    }
    if positions.len() != num_errors {
        return Err(QrError::TooDamaged);
    }

    // The polynomial that tells how wrong each byte is.
    let mut omega = vec![0u8; ec_len];
    for i in 0..ec_len {
        for (j, &lj) in lambda.iter().enumerate() {
            if i + j < ec_len {
                omega[i + j] ^= gf.mul(syndromes[i], lj);
            }
        }
    }

    // Forney: divide it by the derivative of the other one. In this field, only odd powers of the
    // derivative remain.
    let mut repaired = codeword.to_vec();
    let mut corrections = Vec::with_capacity(num_errors);
    for (idx, power, x_inv) in positions {
        let x_k = gf.pow_alpha(power);
        let mut num = 0u8;
        let mut xp = 1u8;
        for &oc in &omega {
            num ^= gf.mul(oc, xp);
            xp = gf.mul(xp, x_inv);
        }
        let mut den = 0u8;
        let mut x_sq_pow = 1u8;
        let x_sq = gf.mul(x_inv, x_inv);
        let mut j = 1usize;
        while j < lambda.len() {
            den ^= gf.mul(lambda[j], x_sq_pow);
            x_sq_pow = gf.mul(x_sq_pow, x_sq);
            j += 2;
        }
        if den == 0 {
            return Err(QrError::TooDamaged);
        }
        let mag = gf.mul(x_k, gf.div(num, den));
        repaired[idx] ^= mag;
        corrections.push((idx, mag));
    }

    // Now all checks have to be zero.
    if rs_syndromes(&repaired, ec_len).iter().any(|&s| s != 0) {
        return Err(QrError::TooDamaged);
    }

    Ok(RsDecodeResult {
        codeword: repaired,
        syndromes,
        locator: lambda,
        corrections,
    })
}

/// Sizes of a QR code and of its parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Spec {
    version: u8,
    size: usize,
    data: usize,
    repair: usize,
    /// How many wrong bytes the standard allows to repair.
    most: usize,
}

const fn spec(version: u8, level: EcLevel) -> Spec {
    let (size, data, repair, most) = match (version, level) {
        (1, EcLevel::L) => (21, 19, 7, 2),
        (1, EcLevel::M) => (21, 16, 10, 4),
        (_, EcLevel::L) => (25, 34, 10, 4),
        (_, EcLevel::M) => (25, 28, 16, 8),
    };
    Spec {
        version,
        size,
        data,
        repair,
        most,
    }
}

/// The smallest size that holds the bytes. The kind of text and its length take 12 bits.
fn smallest(bytes: usize, level: EcLevel) -> Result<Spec, QrError> {
    let fits = |s: &Spec| bytes + 2 <= s.data;
    [spec(1, level), spec(2, level)]
        .into_iter()
        .find(fits)
        .ok_or(QrError::TooLong {
            bytes,
            most: spec(2, level).data - 2,
        })
}

const fn version_of(size: usize) -> Result<u8, QrError> {
    match size {
        21 => Ok(1),
        25 => Ok(2),
        _ => Err(QrError::Size(size)),
    }
}

/// The bytes of the text with its kind (`0100`: bytes) and length in front, filled up to `length`.
fn data_bytes(text: &[u8], length: usize) -> Vec<u8> {
    let mut bits = Vec::with_capacity(8 * length);
    let mut push = |value: usize, count: u32| {
        bits.extend((0..count).rev().map(|i| (value >> i) & 1 == 1));
    };
    push(0b0100, 4);
    push(text.len(), 8);
    for &byte in text {
        push(usize::from(byte), 8);
    }
    // The end is four zeros. With them, the bits always fill whole bytes.
    push(0, 4);
    let byte = |bits: &[bool; 8]| {
        bits.iter()
            .fold(0, |byte, &bit| (byte << 1) | u8::from(bit))
    };
    let bytes = bits.as_chunks::<8>().0.iter().map(byte);
    bytes
        .chain([0xec, 0x11].into_iter().cycle())
        .take(length)
        .collect()
}

/// The 15 format bits: two for the strength, three for the mask, and ten that protect them.
///
/// Any two of the 32 patterns differ in at least seven bits, so three wrong bits do no harm.
#[must_use]
pub fn format_bits(level: EcLevel, mask: u8) -> u32 {
    protect_format((level.format_bits() << 3) | (u32::from(mask) & 7))
}

/// Appends ten check bits to five bits, and flips some so that the result is never all white.
fn protect_format(data: u32) -> u32 {
    let mut rem = data << 10;
    let poly = 0b101_0011_0111_u32;
    for i in (10..15).rev() {
        if ((rem >> i) & 1) == 1 {
            rem ^= poly << (i - 10);
        }
    }
    ((data << 10) | rem) ^ 0b101_0100_0001_0010
}

/// Whether mask `mask` (0 to 7) turns the square in column `x` and row `y` around.
#[must_use]
pub fn mask_bit(mask: u8, x: usize, y: usize) -> bool {
    match mask & 7 {
        0 => (x + y).is_multiple_of(2),
        1 => y.is_multiple_of(2),
        2 => x.is_multiple_of(3),
        3 => (x + y).is_multiple_of(3),
        4 => (y / 2 + x / 3).is_multiple_of(2),
        5 => ((x * y) % 2) + ((x * y) % 3) == 0,
        6 => (((x * y) % 2) + ((x * y) % 3)).is_multiple_of(2),
        _ => (((x + y) % 2) + ((x * y) % 3)).is_multiple_of(2),
    }
}

/// The squares that are the same in every code, and which squares do not belong to the text.
fn build_function_skeleton(version: u8, size: usize) -> (Vec<bool>, Vec<bool>) {
    let mut modules = vec![false; size * size];
    let mut is_fn = vec![false; size * size];
    let set_fn = |m: &mut [bool], f: &mut [bool], x: usize, y: usize, v: bool| {
        if x < size && y < size {
            m[y * size + x] = v;
            f[y * size + x] = true;
        }
    };

    // The three large corner marks with their white border.
    for &(ox, oy) in &[(0usize, 0usize), (size - 7, 0), (0, size - 7)] {
        for dy in -1isize..=7 {
            for dx in -1isize..=7 {
                let px = ox as isize + dx;
                let py = oy as isize + dy;
                if px < 0 || py < 0 || px >= size as isize || py >= size as isize {
                    continue;
                }
                let in_outer = (0..=6).contains(&dx) && (0..=6).contains(&dy);
                let dark = in_outer
                    && ((dx == 0 || dx == 6 || dy == 0 || dy == 6)
                        || ((2..=4).contains(&dx) && (2..=4).contains(&dy)));
                set_fn(&mut modules, &mut is_fn, px as usize, py as usize, dark);
            }
        }
    }

    // The dashed lines between them, which show the size of a square.
    for i in 8..(size - 8) {
        let dark = i.is_multiple_of(2);
        set_fn(&mut modules, &mut is_fn, i, 6, dark);
        set_fn(&mut modules, &mut is_fn, 6, i, dark);
    }

    // The small mark in the fourth corner. The smallest size does not have it.
    if version == 2 {
        for dy in -2isize..=2 {
            for dx in -2isize..=2 {
                let dark = dx.abs().max(dy.abs()) != 1;
                set_fn(
                    &mut modules,
                    &mut is_fn,
                    (18isize + dx) as usize,
                    (18isize + dy) as usize,
                    dark,
                );
            }
        }
    }

    // One square that is always dark, and the places of the format bits.
    set_fn(&mut modules, &mut is_fn, 8, size - 8, true);
    for i in 0..=5 {
        set_fn(&mut modules, &mut is_fn, 8, i, false);
        set_fn(&mut modules, &mut is_fn, i, 8, false);
    }
    set_fn(&mut modules, &mut is_fn, 8, 7, false);
    set_fn(&mut modules, &mut is_fn, 8, 8, false);
    set_fn(&mut modules, &mut is_fn, 7, 8, false);
    for i in 0..8 {
        set_fn(&mut modules, &mut is_fn, size - 1 - i, 8, false);
    }
    for i in 0..7 {
        set_fn(&mut modules, &mut is_fn, 8, size - 7 + i, false);
    }

    (modules, is_fn)
}

/// Where the format bits are, as column and row. Both copies start with the lowest bit.
fn format_places(size: usize) -> [[(usize, usize); 15]; 2] {
    let corner = |i: usize| match i {
        0..=5 => (8, i),
        6 | 7 => (8, i + 1),
        8 => (7, 8),
        _ => (14 - i, 8),
    };
    let edges = |i: usize| {
        if i < 8 {
            (size - 1 - i, 8)
        } else {
            (8, size - 15 + i)
        }
    };
    [std::array::from_fn(corner), std::array::from_fn(edges)]
}

/// Strength and mask from the format bits, or the closest pattern if some bits are wrong.
fn read_format(modules: &[bool], size: usize) -> Result<(EcLevel, u8), QrError> {
    // The other two strengths must be in the list. Otherwise, their codes would be misread.
    let copies = format_places(size).map(|places| {
        let bit = |&(x, y): &(usize, usize)| u32::from(modules[y * size + x]);
        places
            .iter()
            .rev()
            .fold(0, |bits, place| (bits << 1) | bit(place))
    });
    let (wrong, data) = copies
        .iter()
        .flat_map(|copy| {
            (0..32).map(move |data| ((protect_format(data) ^ copy).count_ones(), data))
        })
        .min()
        .ok_or(QrError::Format)?;
    if wrong > 3 {
        return Err(QrError::Format);
    }
    let level = match data >> 3 {
        0b01 => EcLevel::L,
        0b00 => EcLevel::M,
        _ => return Err(QrError::Unsupported),
    };
    Ok((level, (data & 7) as u8))
}

/// Column and row of each bit of the text and the repair bytes: up and down in columns of two
/// squares, starting at the bottom right.
fn data_positions(size: usize, is_fn: &[bool]) -> Vec<(usize, usize)> {
    let mut coords = Vec::with_capacity(size * size);
    let mut right = size as isize - 1;
    let mut upward = true;
    while right >= 1 {
        if right == 6 {
            right = 5;
        }
        for step in 0..size {
            let y = if upward { size - 1 - step } else { step };
            for dx in 0..=1 {
                let x = (right - dx) as usize;
                if !is_fn[y * size + x] {
                    coords.push((x, y));
                }
            }
        }
        upward = !upward;
        right -= 2;
    }
    coords
}

/// Penalty points for what confuses a camera: long lines of one color, blocks of 2 × 2, lines
/// that look like a corner mark, and too much of one color.
#[must_use]
pub fn mask_penalties(modules: &[bool], size: usize) -> [usize; 4] {
    let get = |x: usize, y: usize| modules[y * size + x];
    let mut n1 = 0usize;
    // Five or more squares of one color in a line.
    for row_mode in [true, false] {
        for outer in 0..size {
            let mut run = 1usize;
            let mut prev = if row_mode {
                get(0, outer)
            } else {
                get(outer, 0)
            };
            for inner in 1..size {
                let cur = if row_mode {
                    get(inner, outer)
                } else {
                    get(outer, inner)
                };
                if cur == prev {
                    run += 1;
                } else {
                    if run >= 5 {
                        n1 += 3 + (run - 5);
                    }
                    prev = cur;
                    run = 1;
                }
            }
            if run >= 5 {
                n1 += 3 + (run - 5);
            }
        }
    }

    // Blocks of 2 × 2 squares of one color.
    let mut n2 = 0usize;
    for y in 0..(size - 1) {
        for x in 0..(size - 1) {
            let v = get(x, y);
            if v == get(x + 1, y) && v == get(x, y + 1) && v == get(x + 1, y + 1) {
                n2 += 3;
            }
        }
    }

    // The pattern of a corner mark, with four white squares before or after it.
    let pat_a = [
        true, false, true, true, true, false, true, false, false, false, false,
    ];
    let pat_b = [
        false, false, false, false, true, false, true, true, true, false, true,
    ];
    let mut n3 = 0usize;
    for row_mode in [true, false] {
        for outer in 0..size {
            for start in 0..=(size - 11) {
                let mut ma = true;
                let mut mb = true;
                for k in 0..11 {
                    let v = if row_mode {
                        get(start + k, outer)
                    } else {
                        get(outer, start + k)
                    };
                    if v != pat_a[k] {
                        ma = false;
                    }
                    if v != pat_b[k] {
                        mb = false;
                    }
                }
                if ma || mb {
                    n3 += 40;
                }
            }
        }
    }

    // Ten points for each 5 % away from half dark.
    let dark = modules.iter().filter(|&&m| m).count();
    let total = size * size;
    let pct = (dark * 100) / total;
    let prev5 = (pct / 5) * 5;
    let next5 = prev5 + 5;
    let dev = (prev5.abs_diff(50) / 5).min(next5.abs_diff(50) / 5);
    let n4 = dev * 10;

    [n1, n2, n3, n4]
}

/// A finished QR code and what it was made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrCode {
    /// 1 for 21 squares and 2 for 25 squares.
    pub version: u8,
    /// Number of squares along a side.
    pub size: usize,
    /// Strength of the repair.
    pub level: EcLevel,
    /// Mask that was used, from 0 to 7.
    pub mask: u8,
    /// Number of bytes for the text, its length and the filling.
    pub data_len: usize,
    /// Number of repair bytes.
    pub ec_len: usize,
    /// Number of wrong bytes that a reader may repair.
    pub repairable: usize,
    /// All bytes, the text first and then the repair bytes.
    pub codewords: Vec<u8>,
    /// The squares row by row. Dark squares are true.
    pub modules: Vec<bool>,
    /// The squares that do not belong to a byte: marks, dashed lines and format bits.
    pub is_function: Vec<bool>,
    /// Penalty points of each mask, see [`mask_penalties`].
    pub mask_scores: [usize; 8],
}

impl QrCode {
    /// Which byte each square belongs to, and `None` for marks, format bits and left-over squares.
    #[must_use]
    pub fn byte_of_module(&self) -> Vec<Option<usize>> {
        let mut owner = vec![None; self.size * self.size];
        for (bit, (x, y)) in data_positions(self.size, &self.is_function)
            .into_iter()
            .enumerate()
        {
            owner[y * self.size + x] = Some(bit / 8).filter(|&byte| byte < self.codewords.len());
        }
        owner
    }
}

/// Writes `text` as a QR code with the mask that gets the fewest penalty points, or with `mask`.
///
/// ```
/// use algorithms::networks::qr::{EcLevel, decode_qr, encode_qr};
///
/// let mut code = encode_qr(b"Hello", EcLevel::M, None)?;
/// code.modules[200] ^= true; // a scratch
/// let read = decode_qr(&code.modules, code.size)?;
/// assert_eq!(read.text, b"Hello");
/// assert_eq!(read.repaired.len(), 1);
/// # Ok::<(), algorithms::networks::qr::QrError>(())
/// ```
///
/// # Errors
///
/// [`QrError::TooLong`] for more than 32 bytes with [`EcLevel::L`] or 26 with [`EcLevel::M`].
pub fn encode_qr(text: &[u8], level: EcLevel, mask: Option<u8>) -> Result<QrCode, QrError> {
    let Spec {
        version,
        size,
        data,
        repair,
        most,
    } = smallest(text.len(), level)?;
    let mut codewords = data_bytes(text, data);
    codewords.extend(rs_encode(&codewords, repair));

    let (mut base, is_function) = build_function_skeleton(version, size);
    let places = data_positions(size, &is_function);
    for (bit, &(x, y)) in places.iter().enumerate() {
        // The larger size has seven squares left over. They stay white before the mask.
        base[y * size + x] = codewords
            .get(bit / 8)
            .is_some_and(|b| (b >> (7 - bit % 8)) & 1 == 1);
    }
    let masked = |mask: u8| {
        let mut modules = base.clone();
        for &(x, y) in &places {
            modules[y * size + x] ^= mask_bit(mask, x, y);
        }
        let bits = format_bits(level, mask);
        for (i, (x, y)) in format_places(size)
            .into_iter()
            .flat_map(|copy| copy.into_iter().enumerate())
        {
            modules[y * size + x] = (bits >> i) & 1 == 1;
        }
        modules
    };
    let mask_scores = std::array::from_fn(|m| mask_penalties(&masked(m as u8), size).iter().sum());
    let best = (0..8)
        .min_by_key(|&m| mask_scores[usize::from(m)])
        .unwrap_or(0);
    let mask = mask.map_or(best, |m| m & 7);

    Ok(QrCode {
        version,
        size,
        level,
        mask,
        data_len: data,
        ec_len: repair,
        repairable: most,
        codewords,
        modules: masked(mask),
        is_function,
        mask_scores,
    })
}

/// Takes the mask off and collects the bytes, damaged or not.
///
/// # Errors
///
/// [`QrError::Size`] if the picture is neither 21 nor 25 squares wide.
pub fn extract_codewords(modules: &[bool], size: usize, mask: u8) -> Result<Vec<u8>, QrError> {
    let version = version_of(size)?;
    let Spec { data, repair, .. } = spec(version, EcLevel::L);
    let (_, is_function) = build_function_skeleton(version, size);
    let mut bytes = vec![0; data + repair];
    for (bit, (x, y)) in data_positions(size, &is_function).into_iter().enumerate() {
        if let Some(byte) = bytes.get_mut(bit / 8) {
            *byte |= u8::from(modules[y * size + x] ^ mask_bit(mask, x, y)) << (7 - bit % 8);
        }
    }
    Ok(bytes)
}

/// The text between its length and the filling, or `None` for another kind of text.
#[must_use]
pub fn text_bytes(data: &[u8]) -> Option<Vec<u8>> {
    if data.first()? >> 4 != 0b0100 {
        return None;
    }
    // Everything is shifted by the four bits of the kind.
    let mut shifted = data.windows(2).map(|w| (w[0] << 4) | (w[1] >> 4));
    let length = usize::from(shifted.next()?);
    let text: Vec<u8> = shifted.take(length).collect();
    (text.len() == length).then_some(text)
}

/// What [`decode_qr`] read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrText {
    /// The bytes of the text.
    pub text: Vec<u8>,
    /// Strength of the repair, from the format bits.
    pub level: EcLevel,
    /// Mask, from the format bits.
    pub mask: u8,
    /// Which bytes were wrong.
    pub repaired: Vec<usize>,
}

/// Reads a QR code from its squares alone, and repairs damaged bytes.
///
/// A camera also has to find the code in a photo and to straighten it. That happens before this.
///
/// # Errors
///
/// Every [`QrError`] except [`QrError::TooLong`].
pub fn decode_qr(modules: &[bool], size: usize) -> Result<QrText, QrError> {
    let version = version_of(size)?;
    if modules.len() != size * size {
        return Err(QrError::Size(size));
    }
    let (level, mask) = read_format(modules, size)?;
    let Spec {
        data, repair, most, ..
    } = spec(version, level);
    let fixed = rs_decode(&extract_codewords(modules, size, mask)?, repair, most)?;
    Ok(QrText {
        text: text_bytes(&fixed.codeword[..data]).ok_or(QrError::Unsupported)?,
        level,
        mask,
        repaired: fixed.corrections.iter().map(|&(byte, _)| byte).collect(),
    })
}
