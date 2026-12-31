//! What a program has to do on a graphics card, as plain lists of buffers, kernels and passes.

use std::collections::{BTreeMap, BTreeSet};

/// Workers that start together, in most shaders.
const TEAM: usize = 64;

/// What a buffer is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Shaders read it and write to it.
    Storage,
    /// The same, and it also tells how many teams of workers a pass starts.
    Calls,
    /// Some numbers that are the same for all workers.
    Uniform,
}

/// Memory on the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buffer {
    /// Its name in the shaders.
    pub name: &'static str,
    /// What it is for.
    pub role: Role,
    /// Size in words of 4 bytes.
    pub words: usize,
    /// What it starts with, as the bits of its numbers. Without any, it starts with zeros.
    pub content: Vec<u32>,
}

/// A place in a shader where a buffer goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    /// Bindings of group 0 change with the turn of a pass, and the others with its round.
    pub group: u32,
    /// Number inside of the group.
    pub at: u32,
    /// Its name in the shader.
    pub name: &'static str,
    /// Which buffers of the plan it takes, one after the other.
    pub buffers: Vec<usize>,
}

/// An entry point of a shader that is ready to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kernel {
    /// Text of the shader.
    pub shader: &'static str,
    /// Name of the function.
    pub entry: &'static str,
    /// The buffers that it uses.
    pub bindings: Vec<Binding>,
}

/// How many teams of workers a pass starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// So many.
    Teams(u32),
    /// The card knows it by then: three numbers at this place of the buffer with [`Role::Calls`].
    Call(u32),
}

/// One kernel that runs once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pass {
    /// Its number in the plan.
    pub kernel: usize,
    /// How much of it.
    pub work: Work,
    /// Picks the buffers of group 0. It counts on from the start again after the last one.
    pub turn: usize,
    /// Picks the buffers of the other groups in the same way.
    pub round: usize,
}

/// New content for a part of a buffer, from the outside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Write {
    /// Number of the buffer.
    pub buffer: usize,
    /// First word that changes.
    pub at: usize,
    /// The bits of the new numbers.
    pub words: Vec<u32>,
}

/// All buffers and kernels of a simulation.
///
/// Whoever has a graphics card creates them once. Then it runs the passes of each step in their
/// order. Nothing else is left to decide.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// The memory.
    pub buffers: Vec<Buffer>,
    /// The programs.
    pub kernels: Vec<Kernel>,
    names: BTreeMap<&'static str, Vec<usize>>,
}

impl Plan {
    /// Adds a buffer. Several ones with the same name take turns.
    pub(super) fn buffer(&mut self, name: &'static str, role: Role, words: usize) -> usize {
        self.names.entry(name).or_default().push(self.buffers.len());
        self.buffers.push(Buffer {
            name,
            role,
            words,
            content: Vec::new(),
        });
        self.buffers.len() - 1
    }

    /// Adds a buffer that starts with this content.
    pub(super) fn filled(&mut self, name: &'static str, role: Role, content: Vec<u32>) -> usize {
        let buffer = self.buffer(name, role, content.len());
        self.buffers[buffer].content = content;
        buffer
    }

    /// Gives buffers one more name.
    pub(super) fn also(&mut self, name: &'static str, buffers: &[usize]) {
        self.names.insert(name, buffers.to_vec());
    }

    /// Adds entry points of a shader. Each of them gets the buffers with the names that it uses.
    pub(super) fn kernels<const N: usize>(
        &mut self,
        shader: &'static str,
        entries: [&'static str; N],
    ) -> [usize; N] {
        entries.map(|entry| {
            let bindings = bindings(shader, entry)
                .into_iter()
                .map(|(name, group, at)| Binding {
                    group,
                    at,
                    name,
                    buffers: self.names.get(name).cloned().unwrap_or_default(),
                })
                .collect();
            self.kernels.push(Kernel {
                shader,
                entry,
                bindings,
            });
            self.kernels.len() - 1
        })
    }
}

/// Passes in their order.
pub(super) struct Passes {
    pub list: Vec<Pass>,
    pub turn: usize,
}

impl Passes {
    pub fn new(turn: usize) -> Self {
        let list = Vec::new();
        Self { list, turn }
    }

    pub fn add(&mut self, kernel: usize, work: Work, round: usize) {
        self.list.push(Pass {
            kernel,
            work,
            turn: self.turn,
            round,
        });
    }

    /// One worker for each thing.
    pub fn run(&mut self, kernel: usize, things: usize) {
        self.run_round(kernel, things, 0);
    }

    pub fn run_round(&mut self, kernel: usize, things: usize, round: usize) {
        self.add(kernel, Work::Teams(things.div_ceil(TEAM) as u32), round);
    }
}

/// The words of a text. Of `a.b`, only `a` counts.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
        .filter_map(|word| word.split('.').next())
        .filter(|word| !word.is_empty())
}

/// Reads `@group(0) @binding(1) var<storage> name: type;`.
fn declaration(line: &str) -> Option<(&str, u32, u32)> {
    let (group, rest) = line.strip_prefix("@group(")?.split_once(") @binding(")?;
    let (at, rest) = rest.split_once(") var")?;
    let name = words(rest.split_once(':')?.0).last()?;
    Some((name, group.parse().ok()?, at.parse().ok()?))
}

/// Name, group and place of all buffers that an entry point uses, also in the functions that it
/// calls. A browser refuses a buffer that the shader does not use.
fn bindings<'a>(shader: &'a str, entry: &'a str) -> Vec<(&'a str, u32, u32)> {
    let mut found = Vec::new();
    let mut functions: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut inside = None;
    for line in shader.lines() {
        let line = line.split("//").next().unwrap_or_default().trim_end();
        found.extend(declaration(line));
        if let Some((name, _)) = line.strip_prefix("fn ").and_then(|l| l.split_once('(')) {
            inside = Some(name);
        }
        if let Some(name) = inside {
            functions.entry(name).or_default().push(line);
        }
        if line == "}" {
            inside = None;
        }
    }
    let mut used = BTreeSet::from([entry]);
    let mut open = vec![entry];
    while let Some(function) = open.pop() {
        let text = functions.get(function).into_iter().flatten();
        for word in text.flat_map(|line| words(line)) {
            if used.insert(word) && functions.contains_key(word) {
                open.push(word);
            }
        }
    }
    found.retain(|(name, ..)| used.contains(name));
    found
}
