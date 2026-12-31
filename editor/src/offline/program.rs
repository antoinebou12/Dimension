//! `dimension-render`: scenes of the Studio as pictures and animations, on all cores and without a
//! browser. See `docs/offline-rendering.md`.

use super::arguments::{Arguments, Extra, Request, Source, help};
use super::{Job, MAGIC, Shot};
use crate::Studio;
use crate::clock;
use crate::command::Command;
use algorithms::rendering::sky::Sky;
use exchange::{AnimatedPng, Layer, decode_png, encode_exr_layers, encode_png};
use std::fs::{self, File};
use std::io::{BufWriter, IsTerminal, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Milliseconds between two looks at the clock.
const LOOK: f64 = 400.0;
/// Milliseconds between two lines in a file, where nothing can be erased.
const LINE: f64 = 10_000.0;
/// Steps of the simulation for one command.
const STEPS: u64 = 1000;

pub fn main() -> ExitCode {
    let words = std::env::args_os().skip(1);
    let words = words.map(|word| word.to_string_lossy().into_owned());
    let arguments = match Request::parse(words) {
        Ok(Request::Help) => {
            print!("{}", help());
            return ExitCode::SUCCESS;
        }
        Ok(Request::Version) => {
            println!("dimension-render {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Ok(Request::Render(arguments)) => arguments,
        Err(message) => {
            eprintln!("dimension-render: {message}");
            return ExitCode::from(2);
        }
    };
    let mut printer = Printer::new(arguments.quiet);
    let result = run(&arguments, &mut |progress| printer.show(progress));
    printer.clear();
    match result {
        Ok(summary) => {
            if !arguments.quiet {
                println!("{summary}");
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("dimension-render: {message}");
            ExitCode::FAILURE
        }
    }
}

// ---- Progress

/// How far the work is.
#[derive(Clone, Copy, Debug)]
pub struct Progress {
    /// Number of the picture, from 1, and of all pictures.
    pub picture: usize,
    pub pictures: usize,
    /// Finished share of this picture.
    pub share: f32,
    pub samples: u32,
    pub noise: f32,
    /// Seconds until all pictures are done.
    pub left: f64,
}

struct Printer {
    quiet: bool,
    terminal: bool,
    /// Width of the line that is there now.
    width: usize,
    last: f64,
}

impl Printer {
    fn new(quiet: bool) -> Self {
        Self {
            quiet,
            terminal: std::io::stderr().is_terminal(),
            width: 0,
            last: clock::now(),
        }
    }

    fn show(&mut self, p: &Progress) {
        let now = clock::now();
        if self.quiet || !self.terminal && now - self.last < LINE {
            return;
        }
        self.last = now;
        let mut line = format!(
            "{:3.0} %   {} samples   noise {:.1} %   {} left",
            100.0 * p.share,
            p.samples,
            100.0 * p.noise,
            clock_time(p.left)
        );
        if p.pictures > 1 {
            line = format!("Picture {} of {}   {line}", p.picture, p.pictures);
        }
        if self.terminal {
            eprint!("\r{line:<width$}", width = self.width);
            self.width = line.len();
        } else {
            eprintln!("{line}");
        }
    }

    fn clear(&mut self) {
        if self.width > 0 {
            eprint!("\r{:width$}\r", "", width = self.width);
        }
    }
}

fn clock_time(seconds: f64) -> String {
    let all = seconds.max(0.0).ceil() as u64;
    let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// What was done.
#[derive(Clone, Debug, Default)]
pub struct Summary {
    /// The files that were written.
    pub files: Vec<PathBuf>,
    /// Pictures that were there before.
    pub kept: usize,
    pub pictures: usize,
    pub size: [usize; 2],
    /// Mean number of paths per pixel.
    pub samples: f32,
    pub rays: u64,
    /// Seconds of tracing, and of everything.
    pub traced: f64,
    pub seconds: f64,
}

impl std::fmt::Display for Summary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.pictures == 0 {
            return write!(f, "Nothing to do: all {} pictures are there", self.kept);
        }
        if let (Some(first), Some(last)) = (self.files.first(), self.files.last()) {
            write!(f, "Wrote {}", first.display())?;
            match self.files.len() {
                1 => {}
                2 => write!(f, " and {}", last.display())?,
                n => write!(f, ", {}, and {} more files", last.display(), n - 2)?,
            }
        }
        let [width, height] = self.size;
        write!(
            f,
            "\n{width} x {height} pixels, {:.0} samples per pixel, {} for {} picture{}",
            self.samples,
            clock_time(self.seconds),
            self.pictures,
            if self.pictures == 1 { "" } else { "s" },
        )?;
        if self.kept > 0 {
            write!(f, ", {} kept", self.kept)?;
        }
        let speed = self.rays as f64 / 1e6 / self.traced.max(1e-3);
        write!(f, "\n{speed:.1} million rays per second")
    }
}

// ---- The scene over time

/// A scene that gives its state at any time, as long as the times only go up.
enum Film {
    /// A simulation. It keeps the last two steps, for the times between them.
    Live {
        studio: Box<Studio>,
        step: u64,
        shots: Box<[Option<(u64, Shot)>; 2]>,
    },
    Recorded(Vec<Shot>),
}

impl Film {
    fn open(arguments: &Arguments) -> Result<Self, String> {
        let mut studio = Box::new(Studio::new());
        // A long simulation without its recording needs less memory.
        studio.run(Command::Timeline {
            enabled: Some(false),
            looped: None,
            speed: None,
            clear: None,
        })?;
        match &arguments.source {
            Source::Preset(name) => {
                studio.run(Command::LoadPreset {
                    name: name.clone(),
                    space: None,
                })?;
            }
            Source::File(path) => {
                let place = path.display();
                let bytes = fs::read(path).map_err(|e| format!("{place}: {e}"))?;
                if bytes.starts_with(MAGIC) {
                    let shots = Shot::unpack(&bytes).map_err(|e| format!("{place}: {e}"))?;
                    if shots.is_empty() {
                        return Err(format!("{place}: there is no picture in this file"));
                    }
                    return Ok(Self::Recorded(shots));
                }
                if bytes.starts_with(&MAGIC[..7]) {
                    return Err(format!(
                        "{place}: another version of the Studio made this recording. Save it again"
                    ));
                }
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                studio.import_file(&name, &bytes).map_err(|e| {
                    let e = e.strip_prefix(&*name).unwrap_or(&e);
                    format!("{place}: {}", e.trim_start_matches([':', ' ']))
                })?;
            }
        }
        // The view that fits the scene depends on the shape of the picture.
        let options = (studio.shot())
            .and_then(|shot| shot.options(&arguments.options))
            .map_err(|e| match &arguments.source {
                Source::File(path) => format!("{}: {e}", path.display()),
                Source::Preset(name) => format!("{name}: {e}"),
            })?;
        studio.resize(options.width as f32, options.height as f32, 1.0);
        let view = |name: &str| Command::View { name: name.into() };
        if studio.run(view("camera")).is_err() {
            studio.run(view("home"))?;
        }
        studio.tick(f32::INFINITY);
        Ok(Self::Live {
            studio,
            step: 0,
            shots: Box::new([None, None]),
        })
    }

    /// Seconds of a recording.
    fn duration(&self) -> Option<f32> {
        match self {
            Self::Live { .. } => None,
            Self::Recorded(shots) => shots.last().map(Shot::time),
        }
    }

    fn at(&mut self, time: f32) -> Result<Shot, String> {
        match self {
            Self::Live {
                studio,
                step,
                shots,
            } => {
                let steps = f64::from(time) / f64::from(studio.dt());
                let whole = (steps + 1e-3).floor();
                let share = (steps - whole) as f32;
                let first = whole.max(0.0) as u64;
                let mut look = |goal: u64| -> Result<Shot, String> {
                    if let Some((_, shot)) = shots.iter().flatten().find(|(n, _)| *n == goal) {
                        return Ok(shot.clone());
                    }
                    while *step < goal {
                        let count = (goal - *step).min(STEPS);
                        studio.run(Command::Step {
                            count: Some(count as u32),
                            budget_ms: None,
                        })?;
                        *step += count;
                    }
                    let shot = studio.shot()?;
                    shots.swap(0, 1);
                    shots[1] = Some((goal, shot.clone()));
                    Ok(shot)
                };
                let shot = look(first)?;
                if share < 2e-3 {
                    return Ok(shot);
                }
                Ok(shot.toward(&look(first + 1)?, share))
            }
            Self::Recorded(shots) => {
                let after = shots.partition_point(|shot| shot.time() <= time + 1e-5);
                let (Some(from), Some(to)) = (shots.get(after.max(1) - 1), shots.get(after)) else {
                    return shots.last().cloned().ok_or_else(|| "No picture".into());
                };
                let length = to.time() - from.time();
                let share = (time - from.time()) / length.max(1e-9);
                Ok(if share > 1e-3 {
                    from.toward(to, share)
                } else {
                    from.clone()
                })
            }
        }
    }
}

// ---- Files

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Png,
    Hdr,
    Exr,
}

/// Where the pictures go.
struct Plan {
    /// Names with `#` for the number if there is an animation.
    pictures: Vec<(PathBuf, Format)>,
    film: Option<PathBuf>,
    extras: Vec<Extra>,
}

impl Plan {
    fn new(arguments: &Arguments, animated: bool) -> Result<Self, String> {
        let mut plan = Self {
            pictures: Vec::new(),
            film: None,
            extras: arguments.extras.clone(),
        };
        for output in &arguments.outputs {
            let text = output.to_string_lossy();
            if text.ends_with(['/', '\\']) || output.is_dir() {
                let name = match (&arguments.source, animated) {
                    (_, true) => "####.png".into(),
                    (Source::Preset(name), _) => format!("{name}.png"),
                    (Source::File(path), _) => {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        format!("{}.png", name.split('.').next().unwrap_or("scene"))
                    }
                };
                plan.pictures.push((output.join(name), Format::Png));
                continue;
            }
            let ending = output.extension().unwrap_or_default().to_string_lossy();
            let format = match ending.to_lowercase().as_str() {
                "png" => Format::Png,
                "hdr" => Format::Hdr,
                "exr" => Format::Exr,
                "apng" => {
                    if plan.film.replace(output.clone()).is_some() {
                        return Err(format!("-o {text}: one .apng file is enough"));
                    }
                    continue;
                }
                _ => {
                    return Err(format!(
                        "-o {text}: the name has to end with .png, .hdr, .exr or .apng, or with / \
                         for a folder"
                    ));
                }
            };
            let name = output.file_name().unwrap_or_default().to_string_lossy();
            if animated && !name.contains('#') {
                return Err(format!(
                    "-o {text}: an animation needs # in the name for the number, or a folder that \
                     ends with /"
                ));
            }
            plan.pictures.push((output.clone(), format));
        }
        Ok(plan)
    }

    /// All files of a picture, with what is in them.
    fn files(&self, number: Option<u32>) -> Vec<(PathBuf, Format, Option<Extra>)> {
        let mut all = Vec::new();
        let mut layers_have_a_place = false;
        for (pattern, format) in &self.pictures {
            all.push((numbered(pattern, number), *format, None));
            layers_have_a_place |= *format == Format::Exr;
        }
        let beside = self.pictures.iter().find(|(_, f)| *f != Format::Exr);
        if let (Some((pattern, _)), false) = (beside, layers_have_a_place) {
            for extra in &self.extras {
                let path = numbered(pattern, number);
                let path = path.with_extension(format!("{}.png", extra.name()));
                all.push((path, Format::Png, Some(*extra)));
            }
        }
        all
    }
}

/// Puts the number in the place of the last group of `#`.
fn numbered(pattern: &Path, number: Option<u32>) -> PathBuf {
    let name = pattern.file_name().unwrap_or_default().to_string_lossy();
    let (Some(number), Some(end)) = (number, name.rfind('#')) else {
        return pattern.into();
    };
    let start = name[..end].trim_end_matches('#').len();
    let digits = end + 1 - start;
    let name = format!("{}{number:0digits$}{}", &name[..start], &name[end + 1..]);
    pattern.with_file_name(name)
}

/// The place of a file until it is complete.
fn part(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    path.with_file_name(name)
}

fn make_folder(path: &Path) -> Result<(), String> {
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => {
            fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))
        }
        _ => Ok(()),
    }
}

/// Writes under another name first, so that nobody ever finds half a picture.
fn save(path: &Path, bytes: &[u8]) -> Result<(), String> {
    make_folder(path)?;
    let other = part(path);
    fs::write(&other, bytes)
        .and_then(|()| fs::rename(&other, path))
        .map_err(|e| format!("{}: {e}", path.display()))
}

// ---- One picture

/// Traces until the picture is done or the time is over.
fn trace(job: &mut Job, threads: usize, until: Option<f64>, tell: &mut dyn FnMut(&Job)) {
    let mut count = 1;
    loop {
        let before = clock::now();
        let more = job.tracer.rounds(count, threads);
        let now = clock::now();
        tell(job);
        let room = until.map_or(LOOK, |end| LOOK.min(end - now));
        if !more || room <= 0.0 {
            return;
        }
        let each = (now - before).max(0.01) / f64::from(count);
        count = (room / each).clamp(1.0, 4096.0) as u32;
    }
}

/// Everything that can be in a file.
struct Pictures {
    size: [u32; 2],
    light: Vec<f32>,
    cover: Option<Vec<f32>>,
    rgba: Vec<u8>,
    depth: Vec<f32>,
    objects: Vec<Option<u32>>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 3]>,
}

impl Pictures {
    fn new(job: &mut Job, extras: &[Extra], transparent: bool, threads: usize) -> Self {
        let hides_sky = transparent || job.has_backdrop();
        let [width, height] = job.size().map(|v| v as u32);
        let light = job.film(threads);
        let needs = |all: &[Extra]| extras.iter().any(|extra| all.contains(extra));
        let (depth, objects) = if needs(&[Extra::Depth, Extra::Id]) {
            job.seen(threads)
        } else {
            Default::default()
        };
        Self {
            size: [width, height],
            rgba: job.develop(&light),
            cover: hides_sky.then(|| job.tracer.cover()),
            light,
            depth,
            objects,
            normals: if needs(&[Extra::Normal]) {
                job.tracer.normals()
            } else {
                Vec::new()
            },
            colors: if needs(&[Extra::Albedo]) {
                job.tracer.colors()
            } else {
                Vec::new()
            },
        }
    }

    fn encode(&self, format: Format, extra: Option<Extra>) -> Result<Vec<u8>, String> {
        let [width, height] = self.size;
        if let Some(extra) = extra {
            return Ok(encode_png(width, height, &self.show(extra)));
        }
        match format {
            Format::Png => Ok(encode_png(width, height, &self.rgba)),
            Format::Hdr => Sky::new(width as usize, height as usize, self.light.clone())
                .map(|picture| picture.write_hdr())
                .map_err(|e| e.to_string()),
            Format::Exr => Ok(self.layers()),
        }
    }

    fn layers(&self) -> Vec<u8> {
        let channel = |k: usize| -> Vec<f32> {
            let (pixels, _) = self.light.as_chunks::<3>();
            pixels.iter().map(|v| v[k]).collect()
        };
        let of = |list: &[[f32; 3]], k: usize| list.iter().map(|v| v[k]).collect::<Vec<f32>>();
        let number = |id: &Option<u32>| id.map_or(-1.0, |id| id as f32);
        let mut all: Vec<(&str, Vec<f32>, bool)> = Vec::new();
        for (k, name) in ["R", "G", "B"].into_iter().enumerate() {
            all.push((name, channel(k), false));
        }
        if let Some(cover) = &self.cover {
            all.push(("A", cover.clone(), false));
        }
        if !self.normals.is_empty() {
            for (k, name) in ["normal.X", "normal.Y", "normal.Z"].into_iter().enumerate() {
                all.push((name, of(&self.normals, k), false));
            }
        }
        if !self.colors.is_empty() {
            for (k, name) in ["albedo.R", "albedo.G", "albedo.B"].into_iter().enumerate() {
                all.push((name, of(&self.colors, k), false));
            }
        }
        if !self.depth.is_empty() {
            all.push(("Z", self.depth.clone(), true));
            all.push(("id", self.objects.iter().map(number).collect(), true));
        }
        let layer = |(name, values, exact)| Layer {
            name,
            values,
            exact,
        };
        let layers: Vec<Layer<'_>> = (all.iter())
            .map(|(name, values, exact)| layer((*name, &values[..], *exact)))
            .collect();
        encode_exr_layers(self.size[0], self.size[1], &layers)
    }

    /// An extra picture for the eye.
    fn show(&self, extra: Extra) -> Vec<u8> {
        let byte = |v: f32| (255.0 * v.clamp(0.0, 1.0) + 0.5) as u8;
        let opaque = |[r, g, b]: [u8; 3]| [r, g, b, 255];
        match extra {
            Extra::Depth => {
                let seen = || self.depth.iter().copied().filter(|d| d.is_finite());
                let near = seen().fold(f32::INFINITY, f32::min);
                let far = seen().fold(0.0, f32::max);
                let gray = |d: &f32| {
                    // Near is white. Only the background is black.
                    let share = (d - near) / (far - near).max(1e-6);
                    let light = if d.is_finite() {
                        1.0 - 0.9 * share
                    } else {
                        0.0
                    };
                    opaque([byte(light); 3])
                };
                self.depth.iter().flat_map(gray).collect()
            }
            Extra::Normal => {
                let color = |n: &[f32; 3]| {
                    let none = *n == [0.0; 3];
                    opaque(n.map(|v| if none { 0 } else { byte(0.5 + 0.5 * v) }))
                };
                self.normals.iter().flat_map(color).collect()
            }
            Extra::Albedo => {
                let curve = |v: f32| {
                    if v <= 0.003_130_8 {
                        12.92 * v
                    } else {
                        1.055 * v.powf(1.0 / 2.4) - 0.055
                    }
                };
                let color = |c: &[f32; 3]| opaque(c.map(|v| byte(curve(v.max(0.0)))));
                self.colors.iter().flat_map(color).collect()
            }
            Extra::Id => {
                // Steps of the golden angle keep the hues of neighbors far apart.
                let color = |id: &Option<u32>| {
                    let Some(id) = id else {
                        return opaque([0; 3]);
                    };
                    let hue = (*id as f32 * 0.618_034).fract() * 6.0;
                    let light = [1.0, 0.75, 0.55][*id as usize % 3];
                    let part = |shift: f32| {
                        let away = ((hue + shift) % 6.0 - 3.0).abs() - 1.0;
                        byte(light * (0.15 + 0.85 * away.clamp(0.0, 1.0)))
                    };
                    opaque([part(0.0), part(4.0), part(2.0)])
                };
                self.objects.iter().flat_map(color).collect()
            }
        }
    }
}

// ---- All pictures

/// Renders everything that the arguments ask for.
pub fn run(arguments: &Arguments, report: &mut dyn FnMut(&Progress)) -> Result<Summary, String> {
    let start = clock::now();
    let threads = match arguments.threads {
        0 => std::thread::available_parallelism().map_or(1, usize::from),
        some => some,
    };
    let is_folder = |path: &PathBuf| path.to_string_lossy().ends_with(['/', '\\']);
    let is_film = |path: &PathBuf| {
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("apng"))
    };
    let wants_film = arguments.outputs.iter().any(is_film);
    // Wrong names should be an error before a large scene is read.
    Plan::new(arguments, arguments.frames.is_some())?;
    let mut film = Film::open(arguments)?;
    let frames = match (&arguments.frames, film.duration()) {
        (Some(frames), _) => Some(frames.clone()),
        (None, Some(end)) if wants_film || end > 0.0 && arguments.outputs.iter().any(is_folder) => {
            let rest = (end - arguments.time).max(0.0);
            Some(0..(rest * arguments.fps + 1e-3) as u32 + 1)
        }
        (None, _) if wants_film => {
            return Err("An .apng file needs --frames, for example --frames 0..90".into());
        }
        _ => None,
    };
    let plan = Plan::new(arguments, frames.is_some())?;
    let numbers: Vec<Option<u32>> = match &frames {
        Some(Range { start, end }) => (*start..*end).map(Some).collect(),
        None => vec![None],
    };

    // What is there already?
    let exists = |number: &Option<u32>| {
        let files = plan.files(*number);
        !files.is_empty() && files.iter().all(|(path, ..)| path.exists())
    };
    if !arguments.resume && !arguments.overwrite {
        let pictures = numbers.iter().flat_map(|number| plan.files(*number));
        let mut all = pictures.map(|(path, ..)| path).chain(plan.film.clone());
        if let Some(path) = all.find(|path| path.exists()) {
            return Err(format!(
                "{} is there already. --overwrite replaces it, and --resume keeps it",
                path.display()
            ));
        }
    }
    let keeps = |number: &Option<u32>| arguments.resume && exists(number);
    let has_film = plan.film.as_ref().is_none_or(|path| path.exists());
    let kept = numbers.iter().filter(|number| keeps(number)).count();
    let mut summary = Summary::default();
    let only_film = plan.pictures.is_empty();
    if arguments.resume && has_film && (only_film || kept == numbers.len()) {
        summary.kept = numbers.len();
        return Ok(summary);
    }
    // A film can take over the frames that are there as PNG files.
    let source = (plan.pictures.iter()).find(|(_, format)| *format == Format::Png);
    if let (Some(path), true, None) = (&plan.film, kept > 0, source) {
        return Err(format!(
            "{}: --resume can only use frames that are PNG files. Add -o frames/ or --overwrite",
            path.display()
        ));
    }

    let mut writer: Option<AnimatedPng<BufWriter<File>>> = None;
    let work = numbers.len() - kept;
    let mut spent = 0.0;
    for number in &numbers {
        let add = |writer: &mut Option<AnimatedPng<_>>, size: [u32; 2], rgba: &[u8], alpha| {
            let Some(path) = &plan.film else {
                return Ok(());
            };
            let failed = |e: std::io::Error| format!("{}: {e}", path.display());
            if writer.is_none() {
                make_folder(path)?;
                let out = BufWriter::new(File::create(part(path)).map_err(failed)?);
                let count = numbers.len() as u32;
                let film = AnimatedPng::new(out, size, alpha, count, arguments.fps);
                *writer = Some(film.map_err(failed)?);
            }
            match writer {
                Some(writer) => writer.add(rgba).map_err(failed),
                None => Ok(()),
            }
        };
        if keeps(number) {
            summary.kept += 1;
            if let (Some(_), Some((pattern, _))) = (&plan.film, source) {
                let path = numbered(pattern, *number);
                let failed = |e: String| format!("{}: {e}", path.display());
                let bytes = fs::read(&path).map_err(|e| failed(e.to_string()))?;
                let (width, height, rgba) =
                    decode_png(&bytes).map_err(|e| failed(e.to_string()))?;
                let alpha = rgba.iter().skip(3).step_by(4).any(|a| *a < 255);
                add(&mut writer, [width, height], &rgba, alpha)?;
            }
            continue;
        }

        let begun = clock::now();
        let time = arguments.time + number.unwrap_or(0) as f32 / arguments.fps;
        let mut shot = film.at(time)?;
        let options = shot.options(&arguments.options)?;
        if options.shutter > 0.0 {
            if frames.is_some() && options.shutter > 1.001 / arguments.fps {
                return Err(format!(
                    "--shutter: {} s is longer than a frame of {} s",
                    options.shutter,
                    1.0 / arguments.fps
                ));
            }
            shot.blur(&film.at(time + options.shutter)?);
        }
        let mut job = shot.start(&arguments.options)?;
        drop(shot);

        let done = summary.pictures;
        let tracing = clock::now();
        let until = arguments.time_limit.map(|s| begun + 1000.0 * f64::from(s));
        trace(&mut job, threads, until, &mut |job| {
            let now = clock::now();
            let mut share = job.tracer.progress();
            if let Some(until) = until {
                share = share.max(((now - begun) / (until - begun)) as f32).min(1.0);
            }
            let this = (now - begun) * f64::from(1.0 / share.max(1e-3));
            let mean = (spent + this) / (done + 1) as f64;
            report(&Progress {
                picture: done + 1,
                pictures: work,
                share,
                samples: job.tracer.samples(),
                noise: job.tracer.noise(),
                left: 1e-3 * (this - (now - begun) + mean * (work - done - 1) as f64),
            });
        });
        summary.traced += 1e-3 * (clock::now() - tracing);

        let pictures = Pictures::new(&mut job, &plan.extras, options.transparent, threads);
        for (path, format, extra) in plan.files(*number) {
            let bytes = pictures.encode(format, extra);
            save(
                &path,
                &bytes.map_err(|e| format!("{}: {e}", path.display()))?,
            )?;
            summary.files.push(path);
        }
        add(
            &mut writer,
            pictures.size,
            &pictures.rgba,
            options.transparent,
        )?;
        summary.pictures += 1;
        summary.size = job.size();
        summary.rays += job.tracer.rays();
        summary.samples += job.tracer.effort();
        spent += clock::now() - begun;
    }
    if let (Some(path), Some(writer)) = (&plan.film, writer) {
        // Windows can only rename a closed file.
        drop(writer);
        fs::rename(part(path), path).map_err(|e| format!("{}: {e}", path.display()))?;
        summary.files.push(path.clone());
    }
    std::io::stdout().flush().ok();
    summary.samples /= summary.pictures.max(1) as f32;
    summary.seconds = 1e-3 * (clock::now() - start);
    Ok(summary)
}
