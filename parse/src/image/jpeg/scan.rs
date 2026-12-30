//! One scan: a pass over the image that brings some of the numbers of each block.

use super::bits::{Bits, Codes};
use super::{no_frame, Decoder};
use crate::bytes::{damaged, take};
use crate::error::ParseError;
use algorithms::images::jpeg::ZIGZAG;

/// Which numbers of a block a scan brings, in zigzag order, and which of their bits.
struct Blocks<'a> {
    bits: Bits<'a>,
    first: usize,
    last: usize,
    /// The numbers miss this many bits at the end. Later scans bring them one by one.
    shift: u8,
    /// So many blocks more have nothing in this scan.
    empty: i32,
}

impl Decoder<'_> {
    /// Reads the scan after its header `data`. Returns the place after it.
    pub(super) fn read_scan(&mut self, data: &[u8], at: usize) -> Result<usize, ParseError> {
        if self.is_video {
            self.add_video_codes()?;
        }
        let frame = self.frame.as_mut().ok_or_else(no_frame)?;
        let [count] = take(data, 0)?;
        let parts = data.get(1..1 + 2 * usize::from(count));
        let [first, last, bits] = take(data, 1 + 2 * usize::from(count))?;
        let (refines, shift) = (bits >> 4 != 0, bits & 15);
        let last = if frame.progressive { last } else { 63 };
        let fits = if first == 0 {
            last == 0 || !frame.progressive
        } else {
            frame.progressive && first <= last && last < 64 && count == 1
        };
        if !fits || shift > 13 || !frame.progressive && bits != 0 {
            return Err(damaged("jpeg: wrong header of a scan"));
        }

        // The channels of this scan, each with its codes.
        let mut channels = Vec::new();
        for &[id, tables] in parts.ok_or(ParseError::Eof)?.as_chunks().0 {
            let index = frame.components.iter().position(|c| c.id == id);
            let index = index.ok_or_else(|| damaged("jpeg: unknown channel"))?;
            let component = &mut frame.components[index];
            if component.steps.is_none() {
                component.steps = self.steps.get(component.table).copied().flatten();
            }
            let averages = self.averages.get(usize::from(tables >> 4));
            let details = self.details.get(usize::from(tables & 15));
            let averages = averages.and_then(Option::as_ref);
            let details = details.and_then(Option::as_ref);
            let needs_averages = first == 0 && !refines;
            if component.steps.is_none()
                || needs_averages && averages.is_none()
                || last > 0 && details.is_none()
            {
                return Err(damaged("jpeg: a table is missing"));
            }
            channels.push((index, averages, details));
        }

        // A single channel has no units: its blocks come row by row, and only the visible ones.
        let single = channels.len() == 1;
        let (columns, rows) = match channels[..] {
            [] => return Err(damaged("jpeg: a scan without channels")),
            [(index, ..)] => {
                let c = &frame.components[index];
                (
                    (frame.width * c.across).div_ceil(8 * frame.most.0),
                    (frame.height * c.down).div_ceil(8 * frame.most.1),
                )
            }
            _ => frame.units,
        };
        let mut blocks = Blocks {
            bits: Bits::new(self.file, at),
            first: first.into(),
            last: last.into(),
            shift,
            empty: 0,
        };
        let mut before = vec![0; channels.len()];
        for unit in 0..columns * rows {
            if self.restart > 0 && unit > 0 && unit % self.restart == 0 {
                blocks.bits.restart(((unit / self.restart - 1) % 8) as u8)?;
                blocks.empty = 0;
                before.fill(0);
            }
            for (&(index, averages, details), before) in channels.iter().zip(&mut before) {
                let c = &mut frame.components[index];
                let (across, down) = if single { (1, 1) } else { (c.across, c.down) };
                for i in 0..across * down {
                    let column = unit % columns * across + i % across;
                    let row = unit / columns * down + i / across;
                    let levels = &mut c.levels[64 * (row * c.columns + column)..][..64];
                    if refines {
                        blocks.refine(levels, details)?;
                    } else {
                        blocks.read(levels, averages, details, before)?;
                    }
                }
            }
        }
        Ok(blocks.bits.position())
    }
}

impl Blocks<'_> {
    /// Reads the numbers of a block. `before` is the average of the block before.
    fn read(
        &mut self,
        levels: &mut [i16],
        averages: Option<&Codes>,
        details: Option<&Codes>,
        before: &mut i32,
    ) -> Result<(), ParseError> {
        let mut k = self.first;
        if let (0, Some(codes)) = (k, averages) {
            let size = self.bits.symbol(codes)?;
            if size > 11 {
                return Err(damaged("jpeg: a number is too large"));
            }
            *before = before.wrapping_add(self.bits.number(size)?);
            levels[0] = (*before << self.shift) as i16;
            k = 1;
        }
        let Some(codes) = details.filter(|_| k <= self.last) else {
            return Ok(());
        };
        if self.empty > 0 {
            self.empty -= 1;
            return Ok(());
        }
        while k <= self.last {
            let symbol = self.bits.symbol(codes)?;
            let (zeros, size) = (symbol >> 4, symbol & 15);
            if size == 0 && zeros < 15 {
                self.empty = (1 << zeros) - 1 + self.bits.read(zeros)?;
                return Ok(());
            }
            k += usize::from(zeros);
            if size > 0 {
                if k > self.last {
                    return Err(damaged("jpeg: too many numbers in a block"));
                }
                levels[ZIGZAG[k]] = (self.bits.number(size)? << self.shift) as i16;
            }
            k += 1;
        }
        Ok(())
    }

    /// Brings one more bit for numbers that are known, and new numbers that are only this bit.
    fn refine(&mut self, levels: &mut [i16], details: Option<&Codes>) -> Result<(), ParseError> {
        let bit = 1_i16 << self.shift;
        if self.first == 0 {
            levels[0] |= bit * self.bits.read(1)? as i16;
            return Ok(());
        }
        let mut k = self.first;
        if let (0, Some(codes)) = (self.empty, details) {
            while k <= self.last {
                let symbol = self.bits.symbol(codes)?;
                let mut zeros = symbol >> 4;
                let new = match symbol & 15 {
                    0 if zeros < 15 => {
                        self.empty = (1 << zeros) + self.bits.read(zeros)?;
                        break;
                    }
                    0 => 0,
                    1 if self.bits.read(1)? == 1 => bit,
                    1 => -bit,
                    _ => return Err(damaged("jpeg: a new number is too large")),
                };
                // Go over `zeros` empty places. The known numbers on the way get their bit.
                while k <= self.last {
                    let level = &mut levels[ZIGZAG[k]];
                    k += 1;
                    if *level != 0 {
                        self.add_bit(level, bit)?;
                    } else if zeros > 0 {
                        zeros -= 1;
                    } else {
                        *level = new;
                        break;
                    }
                }
            }
        }
        if self.empty > 0 {
            self.empty -= 1;
            for &place in &ZIGZAG[k..=self.last] {
                if levels[place] != 0 {
                    self.add_bit(&mut levels[place], bit)?;
                }
            }
        }
        Ok(())
    }

    fn add_bit(&mut self, level: &mut i16, bit: i16) -> Result<(), ParseError> {
        if self.bits.read(1)? == 1 && *level & bit == 0 {
            *level = level.saturating_add(bit * level.signum());
        }
        Ok(())
    }
}
