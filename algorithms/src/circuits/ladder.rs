//! Ladder logic: the program of a controller, drawn like a wiring diagram.
//!
//! A rung lets power flow from the left rail to its output if its contacts allow it. The
//! controller reads all inputs, solves the rungs from top to bottom, writes the outputs, and
//! starts again, hundreds of times per second. This is one scan. A rung sees what the rungs above
//! it wrote in the same scan, and what the rungs below it wrote in the scan before.
//!
//! The names follow the standard IEC 61131-3 where it has one. A scan costs one look at each
//! contact at most, and needs no memory of its own.

use std::fmt;

/// The address of a bit: an input, an output, or a note that the program makes for itself.
pub type Bit = usize;

/// A contact looks at one bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contact {
    /// Lets power through while the bit is on. Drawn as `─┤ ├─`.
    Open(Bit),
    /// Lets power through while the bit is off. Drawn as `─┤/├─`.
    Closed(Bit),
}

impl Contact {
    /// The bit that it looks at.
    #[must_use]
    pub fn bit(self) -> Bit {
        let (Self::Open(bit) | Self::Closed(bit)) = self;
        bit
    }

    /// Whether power gets through.
    #[inline]
    #[must_use]
    pub fn passes(self, bits: &[bool]) -> bool {
        match self {
            Self::Open(bit) => bits[bit],
            Self::Closed(bit) => !bits[bit],
        }
    }
}

/// What happens at the right end of a rung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// The bit is on exactly while there is power.
    Coil(Bit),
    /// Power turns the bit on, and it stays on.
    Set(Bit),
    /// Power turns the bit off, and it stays off.
    Reset(Bit),
    /// The bit is on for one scan when the power comes (`R_TRIG`).
    Rise(Bit),
    /// The bit goes on after the power was there for this many milliseconds without a break, and
    /// goes off with the power (`TON`).
    Delay(Bit, u32),
    /// Counts how often the power comes. The bit is on from this count on (`CTU`).
    Count {
        /// The bit that tells that the count is reached.
        done: Bit,
        /// How many times.
        wanted: u32,
        /// While this bit is on, the count is 0.
        reset: Bit,
    },
}

impl Output {
    /// The bit that it writes.
    #[must_use]
    pub fn bit(self) -> Bit {
        match self {
            Self::Coil(bit) | Self::Set(bit) | Self::Reset(bit) => bit,
            Self::Rise(bit) | Self::Delay(bit, _) | Self::Count { done: bit, .. } => bit,
        }
    }
}

/// One line of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rung {
    /// Blocks from left to right, which all must let power through. The contacts of a block are
    /// parallel, and one of them is enough.
    pub blocks: Vec<Vec<Contact>>,
    /// What the power does.
    pub output: Output,
}

impl Rung {
    /// The rung as a line of text, with a name for each bit. A slash is a [`Contact::Closed`].
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::circuits::ladder::{Contact::{Closed, Open}, Output, Rung};
    ///
    /// let blocks = vec![vec![Open(0), Open(2)], vec![Closed(1)]];
    /// let rung = Rung { blocks, output: Output::Coil(2) };
    /// assert_eq!(rung.text(&["Start", "Stop", "Motor"]), "Start | Motor & /Stop = Coil Motor");
    /// ```
    ///
    /// # Panics
    ///
    /// If a bit has no name.
    #[must_use]
    pub fn text(&self, names: &[&str]) -> String {
        let contact = |contact: &Contact| match *contact {
            Contact::Open(bit) => names[bit].to_owned(),
            Contact::Closed(bit) => format!("/{}", names[bit]),
        };
        let blocks = self.blocks.iter().map(|block| {
            let contacts: Vec<_> = block.iter().map(contact).collect();
            contacts.join(" | ")
        });
        let blocks: Vec<_> = blocks.collect();
        let name = names[self.output.bit()];
        let output = match self.output {
            Output::Coil(_) => format!("Coil {name}"),
            Output::Set(_) => format!("Set {name}"),
            Output::Reset(_) => format!("Reset {name}"),
            Output::Rise(_) => format!("Rise {name}"),
            Output::Delay(_, wanted) => format!("Delay {name} {wanted}"),
            Output::Count { wanted, reset, .. } => {
                format!("Count {name} {wanted} {}", names[reset])
            }
        };
        format!("{} = {output}", blocks.join(" & "))
    }
}

/// What a rung remembers from the scan before.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Memory {
    /// Whether there was power at the output.
    pub power: bool,
    /// The milliseconds of a delay, or the count of a counter.
    pub value: u32,
}

/// A rung uses a bit that the controller does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownBit(pub Bit);

impl fmt::Display for UnknownBit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "there is no bit {}", self.0)
    }
}

impl std::error::Error for UnknownBit {}

/// A program with its bits.
///
/// # Examples
///
/// ```
/// use algorithms::circuits::ladder::{Contact::*, Controller, Output::*, Rung};
///
/// const START: usize = 0;
/// const STOP: usize = 1;
/// const MOTOR: usize = 2;
/// // The motor holds itself on, until somebody presses stop.
/// let latch = Rung {
///     blocks: vec![vec![Open(START), Open(MOTOR)], vec![Closed(STOP)]],
///     output: Coil(MOTOR),
/// };
/// let mut controller = Controller::new(vec![latch], 3)?;
/// assert!(!controller.scan(&[false, false], 10)[MOTOR]);
/// assert!(controller.scan(&[true, false], 10)[MOTOR]);
/// assert!(controller.scan(&[false, false], 10)[MOTOR]); // still on
/// assert!(!controller.scan(&[true, true], 10)[MOTOR]); // stop wins
/// # Ok::<(), algorithms::circuits::ladder::UnknownBit>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Controller {
    rungs: Vec<Rung>,
    memories: Vec<Memory>,
    bits: Vec<bool>,
}

impl Controller {
    /// Loads a program. All `bits` start off, and the inputs are the first of them.
    ///
    /// # Errors
    ///
    /// If a rung uses a bit that does not exist.
    pub fn new(rungs: Vec<Rung>, bits: usize) -> Result<Self, UnknownBit> {
        for rung in &rungs {
            let reset = match rung.output {
                Output::Count { reset, .. } => reset,
                output => output.bit(),
            };
            let contacts = rung.blocks.iter().flatten().map(|contact| contact.bit());
            for bit in contacts.chain([rung.output.bit(), reset]) {
                if bit >= bits {
                    return Err(UnknownBit(bit));
                }
            }
        }
        Ok(Self {
            memories: vec![Memory::default(); rungs.len()],
            bits: vec![false; bits],
            rungs,
        })
    }

    /// The program.
    #[must_use]
    pub fn rungs(&self) -> &[Rung] {
        &self.rungs
    }

    /// What each rung remembers.
    #[must_use]
    pub fn memories(&self) -> &[Memory] {
        &self.memories
    }

    /// All bits after the last scan.
    #[must_use]
    pub fn bits(&self) -> &[bool] {
        &self.bits
    }

    /// Runs one scan, `milliseconds` after the one before, and returns all bits.
    ///
    /// The inputs are copied at the start, so they cannot change in the middle of a scan.
    ///
    /// # Panics
    ///
    /// If there are more inputs than bits.
    pub fn scan(&mut self, inputs: &[bool], milliseconds: u32) -> &[bool] {
        let bits = &mut self.bits;
        bits[..inputs.len()].copy_from_slice(inputs);
        for (rung, memory) in self.rungs.iter().zip(&mut self.memories) {
            let passes = |contact: &Contact| contact.passes(bits);
            let power = rung.blocks.iter().all(|block| block.iter().any(passes));
            let rises = power && !memory.power;
            memory.power = power;
            match rung.output {
                Output::Coil(bit) => bits[bit] = power,
                Output::Set(bit) => bits[bit] |= power,
                Output::Reset(bit) => bits[bit] &= !power,
                Output::Rise(bit) => bits[bit] = rises,
                Output::Delay(bit, wanted) => {
                    // The time starts to count in the scan after the one that saw the power come.
                    let passed = if rises { 0 } else { milliseconds };
                    memory.value = if power {
                        memory.value.saturating_add(passed).min(wanted)
                    } else {
                        0
                    };
                    bits[bit] = power && memory.value == wanted;
                }
                Output::Count {
                    done,
                    wanted,
                    reset,
                } => {
                    if bits[reset] {
                        memory.value = 0;
                    } else if rises {
                        memory.value = memory.value.saturating_add(1);
                    }
                    bits[done] = memory.value >= wanted;
                }
            }
        }
        bits
    }
}
