//! What the user asks `dimension-render` for, as words of a command line, and the way back: the
//! command for a scene that is open in the Studio.

use super::job::{FILTERS, INTEGRATORS, MIXINGS, Options, SAMPLERS, VIEWS};
use crate::solid::document::TONE_MAPS;
use crate::solid::props::QUALITIES;
use algorithms::language::edit_distance::suggestions;
use parse::json::{Map, ToJson, Value, json};
use std::fmt::Write;
use std::ops::Range;
use std::path::PathBuf;

pub const HELP: &str = "\
Renders scenes of Dimension Studio on all cores of the processor.

  dimension-render SCENE -o FILE [options]

SCENE is a scene that the Studio saved (scene.dimension.json), or a recording of it (scene.dimshot).
All settings of the tab \"Offline\" are in these files. The options here win over them.

Examples
  dimension-render scene.dimension.json -o out.png
  dimension-render scene.dimension.json -o out.png --size 1920x1080 --samples 256 --integrator path
  dimension-render scene.dimension.json -o frames/ --frames 0..240 --fps 30
  dimension-render scene.dimension.json -o frames/ --frames 0..240 --fps 30 --resume
  dimension-render recording.dimshot -o film.apng --frames 0..90 --shutter 1/60
  dimension-render --preset materials -o out.exr --extra depth,normal,albedo,id

Scene
  --preset NAME          A preset of the Studio instead of a file
  --time SECONDS         Moment of the picture, or of frame 0. The simulation runs until then

Output
  -o, --output FILE      .png, .hdr or .exr (light without limits), or .apng (animated). A folder that
                         ends with / gets numbered PNG files, and # in a name becomes the number, as in
                         out-####.exr. Can be there several times
  --frames FROM..TO      Renders an animation. TO is not part of it
  --fps N                Pictures per second, 30 without this option
  --extra LIST           Also depth, normal, albedo, id: layers of an .exr file, else own PNG files
  --resume               Goes on with an animation, and keeps the frames that are there
  --overwrite            Replaces files that are there

Picture
  --size WIDTHxHEIGHT    In pixels
  --crop X,Y,W,H         Renders only this part of the picture
  --exposure STOPS       Instead of the one of the scene. 1 is twice as bright as 0
  --tone-map NAME        {tones}
  --transparent          Leaves out the sky behind the scene

Camera
  --eye X,Y,Z            Place of the camera
  --target X,Y,Z         Point in the middle of the picture
  --fov DEGREES          Height of the picture
  --ortho METERS         Height of a picture without perspective
  --view NAME            Shows the whole scene: {views}
  --aperture METERS      Radius of the lens. More blurs everything that is not in focus
  --focus METERS         Distance that is sharp. 0 is the target
  --shutter SECONDS      Blurs what moves while the shutter is open, for example 1/60

Light
  --quality NAME         {qualities}: samples, bounces and caustics like in the Studio
  --integrator NAME      {integrators}
  --mixing NAME          How paths find lights: {mixings}
  --samples N            Paths per pixel
  --noise SHARE          Stops where the noise is this small, for example 0.01 for 1 %
  --bounces N            Turns of a path
  --caustics             Finds the light that glass and water gather, which needs many samples.
                         Without it, lamps shine straight through glass. Photons always find it
  --photons N            Photons of a round. 0 is automatic
  --gather METERS        First radius around a photon. 0 is automatic
  --clamp LIGHT          Limit for single bright paths. 0 is no limit
  --reach METERS         How far occlusion looks
  --sampler NAME         {samplers}
  --filter NAME          {filters}
  --seed N               Another number gives other noise
  --denoise, --no-denoise

Work
  --threads N            All cores without this option. The picture is the same for any number
  --time-limit SECONDS   Per picture. Saves what is there by then
  --quiet                Shows no progress
  -h, --help
  -V, --version
";

/// Where the pictures come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    File(PathBuf),
    Preset(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    Depth,
    Normal,
    Albedo,
    Id,
}

impl Extra {
    pub const ALL: [(&str, Self); 4] = [
        ("depth", Self::Depth),
        ("normal", Self::Normal),
        ("albedo", Self::Albedo),
        ("id", Self::Id),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL[self as usize].0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arguments {
    pub source: Source,
    pub outputs: Vec<PathBuf>,
    /// Settings that win over those of the scene, see [`Options`].
    pub options: Value,
    pub time: f32,
    pub frames: Option<Range<u32>>,
    pub fps: f32,
    pub extras: Vec<Extra>,
    /// 0 for all cores.
    pub threads: usize,
    /// In seconds.
    pub time_limit: Option<f32>,
    pub resume: bool,
    pub overwrite: bool,
    pub quiet: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Help,
    Version,
    Render(Box<Arguments>),
}

/// The text for `--help`.
pub fn help() -> String {
    fn names<T>(all: &[(&str, T)]) -> String {
        all.iter().map(|(id, _)| *id).collect::<Vec<_>>().join(", ")
    }
    HELP.replace("{tones}", &names(&TONE_MAPS.map(|(id, _, _)| (id, ()))))
        .replace("{views}", &names(&VIEWS))
        .replace("{qualities}", &names(&QUALITIES.map(|q| (q.0, ()))))
        .replace("{integrators}", &names(&INTEGRATORS))
        .replace("{mixings}", &names(&MIXINGS))
        .replace("{samplers}", &names(&SAMPLERS))
        .replace("{filters}", &names(&FILTERS))
}

/// What the value of an option looks like.
#[derive(Clone, Copy)]
enum Kind {
    Whole,
    Number,
    Name,
    Point,
}

/// Options that are settings of the picture, and their paths there.
const SETTINGS: [(&str, &str, Kind); 24] = [
    ("samples", "samples", Kind::Whole),
    ("bounces", "bounces", Kind::Whole),
    ("photons", "photons", Kind::Whole),
    ("seed", "seed", Kind::Whole),
    ("noise", "noise", Kind::Number),
    ("gather", "gather", Kind::Number),
    ("clamp", "clamp", Kind::Number),
    ("reach", "reach", Kind::Number),
    ("aperture", "aperture", Kind::Number),
    ("focus", "focus", Kind::Number),
    ("shutter", "shutter", Kind::Number),
    ("exposure", "exposure", Kind::Number),
    ("integrator", "integrator", Kind::Name),
    ("mixing", "mixing", Kind::Name),
    ("sampler", "sampler", Kind::Name),
    ("filter", "filter", Kind::Name),
    ("tone-map", "tone_map", Kind::Name),
    ("eye", "camera.eye", Kind::Point),
    ("target", "camera.target", Kind::Point),
    ("fov", "camera.fov", Kind::Number),
    ("ortho", "camera.ortho", Kind::Number),
    ("view", "camera.view", Kind::Name),
    ("size", "size", Kind::Name),
    ("crop", "crop", Kind::Name),
];
const SWITCHES: [(&str, &str, bool); 5] = [
    ("caustics", "caustics", true),
    ("no-caustics", "caustics", false),
    ("denoise", "denoise", true),
    ("no-denoise", "denoise", false),
    ("transparent", "transparent", true),
];
const OTHERS: [&str; 15] = [
    "quality",
    "output",
    "preset",
    "time",
    "frames",
    "fps",
    "extra",
    "threads",
    "time-limit",
    "resume",
    "overwrite",
    "quiet",
    "help",
    "version",
    "size",
];

fn whole(name: &str, text: &str) -> Result<u32, String> {
    text.parse()
        .map_err(|_| format!("--{name}: \"{text}\" is not a whole number"))
}

/// A number, or a fraction such as 1/60.
fn number(name: &str, text: &str) -> Result<f32, String> {
    let value = match text.split_once('/') {
        Some((top, bottom)) => (top.parse().ok())
            .zip(bottom.parse().ok())
            .map(|(top, bottom): (f32, f32)| top / bottom),
        None => text.parse().ok(),
    };
    value
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("--{name}: \"{text}\" is not a number"))
}

fn numbers<const N: usize, T: Copy + Default>(
    name: &str,
    text: &str,
    read: fn(&str, &str) -> Result<T, String>,
) -> Result<[T; N], String> {
    let mut all = [T::default(); N];
    let parts: Vec<&str> = text.split(',').map(str::trim).collect();
    if parts.len() != N {
        return Err(format!(
            "--{name}: \"{text}\" is not {N} numbers with commas between them"
        ));
    }
    for (value, part) in all.iter_mut().zip(parts) {
        *value = read(name, part)?;
    }
    Ok(all)
}

fn positive(name: &str, text: &str) -> Result<f32, String> {
    let value = number(name, text)?;
    if value > 0.0 {
        Ok(value)
    } else {
        Err(format!("--{name}: {text} is not larger than 0"))
    }
}

fn put(options: &mut Map, path: &str, value: Value) {
    match path.split_once('.') {
        Some((group, key)) => {
            let mut inner = options.get(group).and_then(Value::as_object).cloned();
            let inner_map = inner.get_or_insert_with(Map::new);
            inner_map.insert(key.into(), value);
            options.insert(group.into(), inner.unwrap_or_default().into());
        }
        None => {
            options.insert(path.into(), value);
        }
    }
}

impl Request {
    /// Reads the words behind the name of the program.
    pub fn parse(words: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut words = words.into_iter().peekable();
        let mut options = Map::new();
        let mut source: Option<Source> = None;
        let mut quality = Map::new();
        let mut a = Arguments {
            source: Source::Preset(String::new()),
            outputs: Vec::new(),
            options: Value::Null,
            time: 0.0,
            frames: None,
            fps: 30.0,
            extras: Vec::new(),
            threads: 0,
            time_limit: None,
            resume: false,
            overwrite: false,
            quiet: false,
        };
        if words.peek().is_none() {
            return Ok(Self::Help);
        }
        while let Some(word) = words.next() {
            let name = match word.as_str() {
                "-h" => "help",
                "-V" => "version",
                "-o" => "output",
                _ => match word.strip_prefix("--") {
                    Some(name) => name,
                    None if word.starts_with('-') && word.len() > 1 => {
                        return Err(format!("{word} is not an option. See --help"));
                    }
                    None => {
                        let file = Source::File(word.clone().into());
                        if let Some(Source::File(first)) = source.replace(file) {
                            return Err(format!(
                                "Only one scene at a time, not {} and {word}",
                                first.display()
                            ));
                        }
                        continue;
                    }
                },
            };
            // Both `--size 8x8` and `--size=8x8` are fine.
            let (name, mut own) = match name.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (name, None),
            };
            if let Some((_, path, on)) = SWITCHES.iter().find(|(id, ..)| *id == name) {
                options.insert((*path).into(), (*on).into());
                continue;
            }
            match name {
                "help" => return Ok(Self::Help),
                "version" => return Ok(Self::Version),
                "resume" => a.resume = true,
                "overwrite" => a.overwrite = true,
                "quiet" => a.quiet = true,
                _ => {
                    if !OTHERS.contains(&name) && !SETTINGS.iter().any(|(id, ..)| *id == name) {
                        return Err(unknown(name));
                    }
                    let text = own.take().or_else(|| words.next());
                    let text = text.ok_or_else(|| format!("--{name} needs a value. See --help"))?;
                    if name == "quality" {
                        quality = settings_of(&text)?;
                        continue;
                    }
                    a.read(name, &text, &mut source, &mut options)?;
                }
            }
        }
        a.source = source.ok_or("Which scene? Give a file, or --preset NAME. See --help")?;
        if a.outputs.is_empty() {
            return Err("Where to? Give a file, for example -o out.png".into());
        }
        // Single settings win over a quality, whatever comes first.
        quality.extend(options);
        a.options = quality.into();
        a.check()?;
        Ok(Self::Render(Box::new(a)))
    }
}

/// Samples, bounces and caustics of a quality of the Studio.
fn settings_of(quality: &str) -> Result<Map, String> {
    let found = QUALITIES.iter().find(|q| q.0 == quality);
    let Some((_, _, _, [samples, bounces], caustics)) = found else {
        let all = QUALITIES.map(|q| q.0).join(", ");
        return Err(format!("--quality: \"{quality}\" is not one of {all}"));
    };
    let mut settings = Map::new();
    settings.insert("samples".into(), (*samples).into());
    settings.insert("bounces".into(), (*bounces).into());
    settings.insert("caustics".into(), (*caustics).into());
    Ok(settings)
}

fn unknown(name: &str) -> String {
    let settings = SETTINGS.iter().map(|(id, ..)| *id);
    let switches = SWITCHES.iter().map(|(id, ..)| *id);
    let all: Vec<&str> = OTHERS.into_iter().chain(settings).chain(switches).collect();
    match suggestions(name, &all, 3, 1).first() {
        Some((close, _)) => format!("--{name} is not an option. Is it --{close}?"),
        None => format!("--{name} is not an option. See --help"),
    }
}

impl Arguments {
    fn read(
        &mut self,
        name: &str,
        text: &str,
        source: &mut Option<Source>,
        options: &mut Map,
    ) -> Result<(), String> {
        match name {
            "output" => self.outputs.push(text.into()),
            "preset" => *source = Some(Source::Preset(text.into())),
            "time" => self.time = number(name, text)?,
            "fps" => self.fps = positive(name, text)?,
            "time-limit" => self.time_limit = Some(positive(name, text)?),
            "threads" => self.threads = whole(name, text)? as usize,
            "frames" => {
                let range = text.split_once("..").and_then(|(from, to)| {
                    let range = from.trim().parse().ok()?..to.trim().parse().ok()?;
                    (range.start < range.end).then_some(range)
                });
                let range = range
                    .ok_or_else(|| format!("--frames: \"{text}\" is not a range such as 0..240"))?;
                self.frames = Some(range);
            }
            "extra" => {
                for part in text.split(',').map(str::trim) {
                    let found = Extra::ALL.iter().find(|(id, _)| *id == part);
                    let (_, extra) = found.ok_or_else(|| {
                        format!("--extra: \"{part}\" is not one of depth, normal, albedo, id")
                    })?;
                    if !self.extras.contains(extra) {
                        self.extras.push(*extra);
                    }
                }
            }
            "size" => {
                let size = text.split_once(['x', 'X', '×']);
                let size = size.and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
                let (width, height): (u32, u32) =
                    size.ok_or_else(|| format!("--size: \"{text}\" is not like 1920x1080"))?;
                options.insert("width".into(), width.into());
                options.insert("height".into(), height.into());
            }
            "crop" => {
                let part: [u32; 4] = numbers(name, text, whole)?;
                options.insert("crop".into(), json!(part));
            }
            _ => {
                let setting = SETTINGS.iter().find(|(id, ..)| *id == name);
                let (_, path, kind) = setting.ok_or_else(|| unknown(name))?;
                let value = match kind {
                    Kind::Whole => whole(name, text)?.into(),
                    Kind::Number => json!(number(name, text)?),
                    Kind::Name => text.into(),
                    Kind::Point => {
                        let point: [f32; 3] = numbers(name, text, number)?;
                        json!(point)
                    }
                };
                put(options, path, value);
            }
        }
        Ok(())
    }

    /// Finds wrong values before any work starts, under the names that the user knows.
    fn check(&self) -> Result<(), String> {
        let mut own = self.options.as_object().cloned().unwrap_or_default();
        if !own.contains_key("width") {
            // Only the scene knows whether this part is inside of the picture.
            own.remove("crop");
        }
        Options::read(&Value::Null, &own.into()).map_err(|e| named(&e))?;
        if !(0.0..=36_000.0).contains(&self.time) {
            return Err(format!("--time: {} is not between 0 and 36000", self.time));
        }
        Ok(())
    }
}

/// `offline.tone_map: ...` as `--tone-map: ...`
fn named(error: &str) -> String {
    let Some((path, rest)) = error.split_once(':') else {
        return error.into();
    };
    let Some(path) = path.strip_prefix("offline.") else {
        return error.into();
    };
    let found = SETTINGS.iter().find(|(_, own, _)| *own == path);
    let name = match (found, path) {
        (Some((name, ..)), _) => name,
        (None, "width" | "height") => "size",
        _ => return error.into(),
    };
    format!("--{name}:{rest}")
}

/// What the command for the open scene needs besides its settings.
#[derive(Clone, Debug, Default)]
pub struct Moment {
    /// Place, target and height of the picture in degrees, or in meters without perspective.
    pub camera: Option<([f32; 3], [f32; 3], f32, bool)>,
    pub time: f32,
    pub frames: Option<Range<u32>>,
    pub fps: f32,
}

/// The command that renders a scene file with these settings. It always shows the size, the samples
/// and the method, and everything else that differs from the defaults.
pub fn command(file: &str, output: &str, settings: &Value, moment: &Moment) -> String {
    // A scene can come from anyone, and shells run `$(...)` even between quotes. What is left here
    // means nothing to sh, PowerShell and cmd.
    let quoted = |text: &str| {
        let plain = |c: char| c.is_alphanumeric() || "._-/".contains(c);
        let safe = |c: &char| plain(*c) || " #,:()+=@~".contains(*c);
        let text: String = text.replace('\\', "/").chars().filter(safe).collect();
        if !text.is_empty() && text.chars().all(plain) {
            text
        } else {
            format!("\"{text}\"")
        }
    };
    let short = |v: f32| ((f64::from(v) * 1000.0).round() / 1000.0).to_string();
    let mut out = format!("dimension-render {} -o {}", quoted(file), quoted(output));
    let mut add = |text: String| {
        let _ = write!(out, " {text}");
    };
    let defaults = Options::default().to_json();
    let value = |key: &str| match &settings[key] {
        Value::Null => &defaults[key],
        own => own,
    };
    add(format!("--size {}x{}", value("width"), value("height")));
    for (name, path, kind) in SETTINGS {
        if path.contains('.') || matches!(name, "size" | "crop") {
            continue;
        }
        let shown = matches!(name, "samples" | "integrator");
        if !shown && (settings[path].is_null() || settings[path] == defaults[path]) {
            continue;
        }
        let text = match (value(path).as_str(), kind) {
            (Some(text), _) => quoted(text),
            (None, Kind::Number) => (value(path).as_f64().unwrap_or(0.0) as f32).to_string(),
            (None, _) => value(path).to_string(),
        };
        add(format!("--{name} {text}"));
    }
    for (name, path, on) in SWITCHES {
        let own = value(path).as_bool();
        if own == Some(on) && own != defaults[path].as_bool() {
            add(format!("--{name}"));
        }
    }
    if let Some((eye, target, height, orthographic)) = moment.camera {
        let point = |p: [f32; 3]| p.map(short).join(",");
        let height = short(height);
        let lens = if orthographic { "ortho" } else { "fov" };
        let (eye, target) = (point(eye), point(target));
        add(format!("--eye {eye} --target {target} --{lens} {height}"));
    }
    if moment.time > 0.0 {
        add(format!("--time {}", short(moment.time)));
    }
    if let Some(frames) = &moment.frames {
        add(format!("--frames {}..{}", frames.start, frames.end));
        add(format!("--fps {}", moment.fps));
    }
    out
}
