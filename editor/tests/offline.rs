//! The program `dimension-render`, from its command line to the files.

use editor::Studio;
use editor::offline::arguments::{Arguments, Request};
use editor::offline::program::{Summary, run};
use exchange::decode_png;
use parse::json::{Value, json};
use std::fs;
use std::path::PathBuf;

/// A folder that is gone after the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self, name: &str) -> String {
        format!("{}/{name}", self.0.to_string_lossy().replace('\\', "/"))
    }

    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(self.path(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn arguments(command: &str) -> Arguments {
    let words = command.split_whitespace().map(String::from);
    match Request::parse(words) {
        Ok(Request::Render(arguments)) => *arguments,
        other => panic!("{command}: {other:?}"),
    }
}

fn render(command: &str) -> Result<Summary, String> {
    run(&arguments(command), &mut |_| {})
}

fn command(studio: &mut Studio, command: Value) {
    let text = command.to_string();
    studio
        .run_json(&text)
        .unwrap_or_else(|e| panic!("{text}: {e}"));
}

/// A red ball that falls onto the floor, without any other movement.
fn falling_ball() -> Studio {
    let mut studio = Studio::new();
    command(&mut studio, json!({"type": "new_scene", "space": "3d"}));
    let set = json!({"material.color": "#ff2000"});
    let ball = json!({"type": "add", "kind": "sphere", "at": [0, 2, 0], "set": set});
    command(&mut studio, ball);
    studio
}

const SMALL: &str = "--size 48x32 --samples 4 --bounces 2 --threads 2";
const FRONT: &str = "--eye 0,1.2,6 --target 0,1.2,0 --fov 40";

/// Height of the middle of the red pixels, from 0 at the top to 1.
fn height_of_red(png: &[u8]) -> f32 {
    let (width, height, rgba) = decode_png(png).unwrap();
    let rows = rgba.chunks(4 * width as usize).zip(0..);
    let red = rows.flat_map(|(row, y)| {
        let pixels = row.as_chunks::<4>().0.iter();
        pixels
            .filter(|p| p[0] > 90 && p[0] / 2 > p[1].max(p[2]))
            .map(move |_| y as f32)
    });
    let red: Vec<f32> = red.collect();
    assert!(red.len() > 8, "no red ball");
    red.iter().sum::<f32>() / red.len() as f32 / height as f32
}

#[test]
fn the_studio_shows_the_command_for_its_settings() {
    let mut studio = falling_ball();
    let settings = json!({
        "width": 320, "height": 200, "samples": 77, "integrator": "photons", "mixing": "balance",
        "noise": 0.02, "sampler": "blue_noise", "denoise": false, "transparent": true,
        "shutter": 0.01, "aperture": 0.05, "clamp": 3.5, "seed": 9,
    });
    let settings = settings.as_object().unwrap();
    for (key, value) in settings {
        let path = format!("offline.{key}");
        let set = json!({"type": "set", "path": path, "value": value});
        command(&mut studio, set);
    }
    let text = studio.offline_command("a ball.json", "film/", Some(90), 24.0);
    let start = "dimension-render \"a ball.json\" -o film/ --size 320x200";
    assert!(text.starts_with(start), "{text}");
    let read = arguments(&text.replacen(start, "ball.json -o film/ --size 320x200", 1));
    assert_eq!((read.frames, read.fps), (Some(0..90), 24.0));
    for (key, value) in settings {
        let same = match (read.options[key.as_str()].as_f64(), value.as_f64()) {
            (Some(a), Some(b)) => (a - b).abs() < 1e-6,
            _ => read.options[key.as_str()] == *value,
        };
        assert!(same, "{key} in {text}");
    }
    // The four qualities are those of the Studio.
    for quality in ["draft", "good", "fine", "glass"] {
        let set = json!({"type": "set", "path": "offline.quality", "value": quality});
        command(&mut studio, set);
        let text = studio.offline_command("a.json", "a.png", None, 24.0);
        let [shown, named] = [
            arguments(text.trim_start_matches("dimension-render ")),
            arguments(&format!("a.json -o a.png --quality {quality}")),
        ];
        for (key, value) in named.options.as_object().unwrap() {
            let usual = matches!((key.as_str(), value.as_f64()), ("bounces", Some(8.0)))
                || *value == json!(false);
            let own = &shown.options[key.as_str()];
            assert!(own == value || usual && own.is_null(), "{key} in {text}");
        }
    }
    let eye = &read.options["camera"]["eye"];
    assert!(eye.as_array().is_some_and(|eye| eye.len() == 3), "{text}");
    // Names from a strange scene cannot start other programs.
    let text = studio.offline_command("a$(b)`c`\"'”;\n d&e|f%g%\\.json", "a.png", None, 24.0);
    let start = "dimension-render \"a(b)c defg/.json\" -o a.png --size";
    assert!(text.starts_with(start), "{text}");
    let options = json!({"samples": "1\n$(b)", "integrator": "\"`c`\"", "denoise": "$(d)"});
    let text = editor::offline::arguments::command("a", "b", &options, &Default::default());
    let end = "--size 1280x720 --samples \"1(b)\" --integrator c";
    assert_eq!(text, format!("dimension-render a -o b {end}"));

    // The camera of this scene rides along. A film looks through it, but not after the view turned.
    let scene = json!({"type": "load_preset", "name": "railway"});
    command(&mut studio, scene);
    let film = |studio: &Studio| studio.offline_command("a.json", "a/", Some(60), 30.0);
    assert!(!film(&studio).contains("--eye"), "{}", film(&studio));
    command(&mut studio, json!({"type": "view", "name": "home"}));
    assert!(film(&studio).contains("--eye"), "{}", film(&studio));
}

#[test]
fn wrong_words_get_a_helpful_answer() {
    for (words, answer) in [
        ("a.json", "-o out.png"),
        ("-o a.png", "Which scene"),
        ("a.json -o a.png --sample 4", "Is it --samples?"),
        ("a.json -o a.png --samples many", "--samples: \"many\""),
        ("a.json -o a.png --samples 0", "--samples: 0 is not between"),
        ("a.json -o a.png --size 1920", "1920x1080"),
        ("a.json -o a.png --integrator magic", "path, photons"),
        ("a.json -o a.png --tone-map x", "--tone-map: \"x\""),
        ("a.json -o a.png --view behind", "--view: \"behind\""),
        ("a.json -o a.png --frames 5..5", "0..240"),
        (
            "a.json -o a.png --size 64x64 --crop 60,0,8,8",
            "--crop: 60,0,8,8",
        ),
    ] {
        let error = Request::parse(words.split(' ').map(String::from)).unwrap_err();
        assert!(error.contains(answer), "{words}: {error}");
    }
    for (command, answer) in [
        ("missing.json -o a.png", "missing.json: "),
        ("--preset nothing -o a.png", "nothing"),
        ("a.json -o a.jpg", "a.jpg"),
        ("a.json -o a.png --frames 0..2", "needs #"),
    ] {
        let error = render(command).unwrap_err();
        assert!(error.contains(answer), "{command}: {error}");
    }
}

#[test]
fn a_scene_file_becomes_a_picture_and_its_layers() {
    let folder = Folder::new("dimension-render-still");
    let mut studio = falling_ball();
    let scene = studio.export_file("json", "").unwrap();
    fs::write(folder.path("ball.dimension.json"), &scene).unwrap();
    let start = format!("{} {SMALL} {FRONT}", folder.path("ball.dimension.json"));
    let out = folder.path("new/a.png");
    let still = format!("{start} -o {out}");
    let summary = render(&format!("{still} --extra depth,normal,albedo,id")).unwrap();
    assert_eq!(summary.files.len(), 5, "{summary}");
    let picture = folder.read("new/a.png");
    assert_eq!(decode_png(&picture).unwrap().0, 48);
    for extra in ["depth", "normal", "albedo", "id"] {
        let (width, height, rgba) =
            decode_png(&folder.read(&format!("new/a.{extra}.png"))).unwrap();
        let ball = 4 * (9 * width as usize + 24);
        assert!(
            (width, height) == (48, 32) && rgba[ball..ball + 3] != rgba[..3],
            "{extra}"
        );
    }

    // Nothing is lost by accident.
    let error = render(&still).unwrap_err();
    assert!(error.contains("a.png") && error.contains("--overwrite"));
    assert!(folder.read("new/a.png") == picture);
    render(&format!("{still} --overwrite --seed 5")).unwrap();
    assert!(folder.read("new/a.png") != picture);

    // Later, the ball is lower.
    let light = format!("{} -o {}", folder.path("b.exr"), folder.path("b.hdr"));
    let later = format!(
        "{start} --time 0.4 --shutter 1/50 -o {} -o {light}",
        folder.path("b.png")
    );
    render(&format!("{later} --extra depth,id")).unwrap();
    let (before, after) = (
        height_of_red(&picture),
        height_of_red(&folder.read("b.png")),
    );
    assert!(after > before + 0.1, "from {before} to {after}");
    assert!(folder.read("b.hdr").starts_with(b"#?RADIANCE"));
    let exr = folder.read("b.exr");
    let names = exr[..400].windows(3);
    assert!(exr.starts_with(&[0x76, 0x2f, 0x31, 0x01]) && names.into_iter().any(|w| w == b"id\0"));

    // Sensors and the thoughts of a robot have no shape.
    let robot = folder.path("robot.png");
    render(&format!(
        "--preset slam-rooms --time 0.1 {SMALL} -o {robot}"
    ))
    .unwrap();

    // Errors name the file and the value.
    let wrong = String::from_utf8(scene).unwrap();
    let wrong = wrong.replacen("\"samples\": 256", "\"samples\": 0", 1);
    fs::write(folder.path("wrong.json"), wrong).unwrap();
    let error = render(&format!(
        "{} -o {}",
        folder.path("wrong.json"),
        folder.path("c.png")
    ));
    let error = error.unwrap_err();
    assert!(
        error.contains("wrong.json") && error.contains("samples: 0"),
        "{error}"
    );
}

#[test]
fn animations_go_on_where_they_stopped() {
    let folder = Folder::new("dimension-render-film");
    let mut studio = falling_ball();
    let scene = studio.export_file("json", "").unwrap();
    fs::write(folder.path("ball.json"), scene).unwrap();
    let start = format!("{} {SMALL} {FRONT} --fps 10", folder.path("ball.json"));
    let frames = folder.path("frames/");
    let some = render(&format!("{start} --frames 0..2 -o {frames}")).unwrap();
    assert_eq!((some.pictures, some.kept), (2, 0));
    let first = folder.read("frames/0001.png");
    let film = folder.path("film.apng");
    let all = format!("{start} --frames 0..5 -o {frames} -o {film}");
    assert!(render(&all).unwrap_err().contains("--resume"));
    let rest = render(&format!("{all} --resume")).unwrap();
    assert_eq!((rest.pictures, rest.kept), (3, 2));
    assert!(folder.read("frames/0001.png") == first);
    let heights: Vec<f32> = (0..5)
        .map(|i| height_of_red(&folder.read(&format!("frames/{i:04}.png"))))
        .collect();
    assert!(
        heights.is_sorted() && heights[4] > heights[0] + 0.1,
        "{heights:?}"
    );
    // Its first picture is also there for programs that know nothing about animations.
    let still = decode_png(&folder.read("film.apng")).unwrap();
    assert!(still == decode_png(&folder.read("frames/0000.png")).unwrap());
    let nothing = render(&format!("{all} --resume")).unwrap();
    assert_eq!((nothing.pictures, nothing.kept), (0, 5));

    // A recording gives the same pictures without a simulation.
    command(&mut studio, json!({"type": "step", "count": 30}));
    fs::write(folder.path("ball.dimshot"), studio.offline_film().unwrap()).unwrap();
    let start = start.replace("ball.json", "ball.dimshot");
    let again = folder.path("again-##.png");
    render(&format!("{start} --frames 0..5 -o {again}")).unwrap();
    for i in 0..5 {
        let (a, b) = (format!("again-{i:02}.png"), format!("frames/{i:04}.png"));
        let same = (height_of_red(&folder.read(&a)) - height_of_red(&folder.read(&b))).abs() < 0.02;
        assert!(same, "frame {i}");
    }
}
