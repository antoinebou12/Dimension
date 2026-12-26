//! A small decoder for the files of the encoder, written from the standard (ITU-T T.81).
//!
//! It reads everything from the file, also the tables. So a wrong table or a wrong length shows up
//! as a wrong picture. Only the cosines and the colors come from the crate, with their own tests.

use algorithms::images::jpeg::{ZIGZAG, inverse_dct, to_rgb};

pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

struct Component {
    blocks: usize,
    steps: usize,
    tables: [usize; 2],
    average: i32,
    pixels: Vec<f32>,
    width: usize,
}

/// Bits of the image data, from the highest one of each byte.
struct Bits<'a> {
    bytes: std::slice::Iter<'a, u8>,
    byte: u8,
    left: u32,
}

impl Bits<'_> {
    fn next(&mut self) -> u32 {
        if self.left == 0 {
            self.byte = *self.bytes.next().expect("the data ends too early");
            if self.byte == 0xff {
                assert_eq!(self.bytes.next(), Some(&0), "a marker inside of the data");
            }
            self.left = 8;
        }
        self.left -= 1;
        u32::from(self.byte >> self.left) & 1
    }

    /// Follows the code bit by bit. A table has 16 counts and then the symbols.
    fn symbol(&mut self, table: &[u8]) -> u8 {
        let (mut code, mut first, mut before) = (0, 0, 0);
        for &count in &table[..16] {
            code = (code << 1) | self.next();
            let count = u32::from(count);
            if code < first + count {
                return table[16 + (before + code - first) as usize];
            }
            before += count;
            first = (first + count) << 1;
        }
        panic!("no such code");
    }

    fn number(&mut self, size: u8) -> i32 {
        let bits = (0..size).fold(0, |v, _| (v << 1) | self.next()) as i32;
        // Numbers that start with a 0 are negative.
        if size > 0 && bits < 1 << (size - 1) {
            bits - (1 << size) + 1
        } else {
            bits
        }
    }
}

pub fn decode(file: &[u8]) -> Picture {
    assert_eq!(file[..2], [0xff, 0xd8]);
    assert_eq!(file[file.len() - 2..], [0xff, 0xd9]);
    let word = |at: usize| usize::from(u16::from_be_bytes([file[at], file[at + 1]]));
    let mut at = 2;
    let mut steps = [const { Vec::new() }; 2];
    let mut codes = [const { [const { Vec::new() }; 2] }; 2];
    let (mut width, mut height) = (0, 0);
    let mut components: Vec<Component> = Vec::new();
    loop {
        let (marker, start) = (word(at), at + 4);
        at += 2 + word(at + 2);
        let data = &file[start..at];
        match marker {
            0xffe0 => assert_eq!(&data[..5], b"JFIF\0"),
            0xffdb => steps[usize::from(data[0])] = data[1..].to_vec(),
            0xffc4 => {
                let symbols: usize = data[1..17].iter().map(|&n| usize::from(n)).sum();
                assert_eq!(data.len(), 17 + symbols);
                codes[usize::from(data[0] >> 4)][usize::from(data[0] & 15)] = data[1..].to_vec();
            }
            0xffc0 => {
                assert_eq!((data[0], data[5]), (8, 3));
                (height, width) = (word(start + 1), word(start + 3));
                for part in data[6..].chunks(3) {
                    assert_eq!(part[1] >> 4, part[1] & 15);
                    components.push(Component {
                        blocks: usize::from(part[1] & 15),
                        steps: usize::from(part[2]),
                        tables: [0, 0],
                        average: 0,
                        pixels: Vec::new(),
                        width: 0,
                    });
                }
            }
            0xffda => {
                for (component, part) in components.iter_mut().zip(data[1..].chunks(2)) {
                    component.tables = [part[1] >> 4, part[1] & 15].map(usize::from);
                }
                break;
            }
            _ => panic!("unknown marker {marker:x}"),
        }
    }

    let most = components.iter().map(|c| c.blocks).max().unwrap();
    let (across, down) = (width.div_ceil(8 * most), height.div_ceil(8 * most));
    for c in &mut components {
        c.width = across * c.blocks * 8;
        c.pixels = vec![0.0; c.width * down * c.blocks * 8];
    }
    let mut bits = Bits {
        bytes: file[at..file.len() - 2].iter(),
        byte: 0,
        left: 0,
    };
    for unit in 0..across * down {
        for c in &mut components {
            for k in 0..c.blocks * c.blocks {
                let steps = &steps[c.steps];
                let size = bits.symbol(&codes[0][c.tables[0]]);
                c.average += bits.number(size);
                let mut block = [0.0; 64];
                block[0] = (c.average * i32::from(steps[0])) as f32;
                let mut i = 1;
                while i < 64 {
                    let symbol = bits.symbol(&codes[1][c.tables[1]]);
                    if symbol == 0 {
                        break;
                    }
                    i += usize::from(symbol >> 4);
                    let value = bits.number(symbol & 15);
                    block[ZIGZAG[i]] = (value * i32::from(steps[i])) as f32;
                    i += 1;
                }
                let column = (unit % across * c.blocks + k % c.blocks) * 8;
                let row = (unit / across * c.blocks + k / c.blocks) * 8;
                for (i, value) in inverse_dct(&block).iter().enumerate() {
                    c.pixels[(row + i / 8) * c.width + column + i % 8] = value + 128.0;
                }
            }
        }
    }
    assert_eq!(bits.bytes.len(), 0, "bytes after the last block");

    let mut rgb = Vec::new();
    for (y, x) in (0..height).flat_map(|y| (0..width).map(move |x| (y, x))) {
        let color = [0, 1, 2].map(|i| {
            let c = &components[i];
            let factor = most / c.blocks;
            c.pixels[y / factor * c.width + x / factor]
        });
        rgb.extend(to_rgb(color));
    }
    Picture { width, height, rgb }
}
