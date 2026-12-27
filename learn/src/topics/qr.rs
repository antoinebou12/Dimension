//! Bindings of `algorithms::networks::qr`.

use algorithms::networks::qr::{self, EcLevel, QrCode, QrText};
use wasm_bindgen::prelude::*;

fn level(strong: bool) -> EcLevel {
    if strong { EcLevel::M } else { EcLevel::L }
}

fn bytes(squares: &[bool]) -> Vec<u8> {
    squares.iter().map(|&dark| u8::from(dark)).collect()
}

/// A QR code and a copy of it that gets dirty.
#[wasm_bindgen]
pub struct QrLab {
    code: QrCode,
    dirty: Vec<bool>,
    owner: Vec<Option<usize>>,
    read: Result<QrText, String>,
}

#[wasm_bindgen]
impl QrLab {
    /// Writes a text. A `mask` from 0 to 7 is used as it is, and any other number means the best.
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str, strong: bool, mask: i32) -> Result<Self, String> {
        let mask = u8::try_from(mask).ok().filter(|mask| *mask < 8);
        let code =
            qr::encode_qr(text.as_bytes(), level(strong), mask).map_err(|e| e.to_string())?;
        let mut lab = Self {
            dirty: code.modules.clone(),
            owner: code.byte_of_module(),
            read: Err(String::new()),
            code,
        };
        lab.read();
        Ok(lab)
    }

    fn read(&mut self) {
        self.read = qr::decode_qr(&self.dirty, self.code.size).map_err(|e| e.to_string());
    }

    /// Squares along a side.
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> usize {
        self.code.size
    }

    #[wasm_bindgen(getter)]
    pub fn mask(&self) -> u8 {
        self.code.mask
    }

    /// Number of bytes for the text.
    #[wasm_bindgen(getter, js_name = textBytes)]
    pub fn text_bytes(&self) -> usize {
        self.code.data_len
    }

    /// Number of repair bytes.
    #[wasm_bindgen(getter, js_name = repairBytes)]
    pub fn repair_bytes(&self) -> usize {
        self.code.ec_len
    }

    /// How many wrong bytes a reader may repair.
    #[wasm_bindgen(getter)]
    pub fn repairable(&self) -> usize {
        self.code.repairable
    }

    /// The clean squares row by row, with 1 for dark.
    pub fn clean(&self) -> Vec<u8> {
        bytes(&self.code.modules)
    }

    /// The dirty squares.
    pub fn dirty(&self) -> Vec<u8> {
        bytes(&self.dirty)
    }

    /// The byte of each square, -1 for marks and format bits, and -2 for squares without a use.
    pub fn owners(&self) -> Vec<i32> {
        let owner = self.owner.iter().zip(&self.code.is_function);
        owner
            .map(|(byte, mark)| byte.map_or(if *mark { -1 } else { -2 }, |b| b as i32))
            .collect()
    }

    /// Penalty points of the eight masks.
    pub fn penalties(&self) -> Vec<u32> {
        self.code.mask_scores.iter().map(|&s| s as u32).collect()
    }

    /// Penalty points of the used mask for its four rules.
    pub fn rules(&self) -> Vec<u32> {
        qr::mask_penalties(&self.code.modules, self.code.size)
            .iter()
            .map(|&s| s as u32)
            .collect()
    }

    /// Turns one square around, or makes it wrong or right.
    pub fn paint(&mut self, column: usize, row: usize, wrong: bool) {
        if column < self.code.size && row < self.code.size {
            let square = row * self.code.size + column;
            self.dirty[square] = self.code.modules[square] ^ wrong;
            self.read();
        }
    }

    /// Makes all squares right again.
    pub fn wipe(&mut self) {
        self.dirty.clone_from(&self.code.modules);
        self.read();
    }

    /// Which bytes have at least one wrong square.
    #[wasm_bindgen(js_name = wrongBytes)]
    pub fn wrong_bytes(&self) -> Vec<u32> {
        let squares = self.dirty.iter().zip(&self.code.modules).zip(&self.owner);
        let wrong = squares.filter(|((dirty, clean), _)| dirty != clean);
        let mut wrong: Vec<u32> = wrong
            .filter_map(|(_, byte)| byte.map(|b| b as u32))
            .collect();
        wrong.sort_unstable();
        wrong.dedup();
        wrong
    }

    /// What a reader gets out of the dirty squares, or nothing.
    #[wasm_bindgen(getter)]
    pub fn text(&self) -> Option<String> {
        let read = self.read.as_ref().ok()?;
        Some(String::from_utf8_lossy(&read.text).into_owned())
    }

    /// Why the reader failed.
    #[wasm_bindgen(getter)]
    pub fn problem(&self) -> Option<String> {
        self.read.as_ref().err().cloned()
    }
}

/// The squares that a mask turns around, for a code of `size` squares.
#[wasm_bindgen(js_name = qrMask)]
pub fn qr_mask(mask: u8, size: usize) -> Vec<u8> {
    let size = size.min(25);
    (0..size * size)
        .map(|i| u8::from(qr::mask_bit(mask, i % size, i / size)))
        .collect()
}

/// Five bytes with their two repair bytes.
#[wasm_bindgen(js_name = qrProtect)]
pub fn qr_protect(data: &[u8]) -> Vec<u8> {
    [data, &qr::rs_encode(data, 2)].concat()
}

/// The two checks of the bytes, then the exponents of both, and then the number of the wrong byte
/// and the bits to turn around. Numbers that do not exist are -1.
#[wasm_bindgen(js_name = qrRepair)]
pub fn qr_repair(bytes: &[u8]) -> Vec<i32> {
    let field = qr::Gf256::new();
    let checks = qr::rs_syndromes(bytes, 2);
    let power = |check: u8| {
        if check == 0 {
            -1
        } else {
            i32::from(field.log_alpha(check))
        }
    };
    let fixed = qr::rs_decode(bytes, 2, 1)
        .ok()
        .and_then(|r| r.corrections.first().copied());
    let (place, bits) = fixed.map_or((-1, -1), |(place, bits)| (place as i32, i32::from(bits)));
    vec![
        checks[0].into(),
        checks[1].into(),
        power(checks[0]),
        power(checks[1]),
        place,
        bits,
    ]
}
