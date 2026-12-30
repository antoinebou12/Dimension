//! Draws a test scene of the studio renderer into a PNG:
//!
//! `cargo run -p render --example studio -- studio.png shading=toon tone=agx samples=1`

mod png;
mod scene;

use render::studio::{Shading, StudioRenderer, ToneMap, ViewSettings};

const SHADINGS: [(&str, Shading); 14] = [
    ("pbr", Shading::Pbr),
    ("matte", Shading::Matte),
    ("phong", Shading::Phong),
    ("toon", Shading::Toon),
    ("clay", Shading::Clay),
    ("flat", Shading::Flat),
    ("albedo", Shading::Albedo),
    ("normals", Shading::Normals),
    ("depth", Shading::Depth),
    ("roughness", Shading::Roughness),
    ("metallic", Shading::Metallic),
    ("uv", Shading::Uv),
    ("id", Shading::Id),
    ("environment", Shading::Environment),
];

const TONE_MAPS: [(&str, ToneMap); 5] = [
    ("linear", ToneMap::Linear),
    ("reinhard", ToneMap::Reinhard),
    ("aces", ToneMap::Aces),
    ("agx", ToneMap::Agx),
    ("neutral", ToneMap::Neutral),
];

fn named<T: Copy>(list: &[(&str, T)], name: &str) -> Result<T, String> {
    list.iter()
        .find(|(known, _)| *known == name)
        .map(|(_, value)| *value)
        .ok_or_else(|| format!("unknown name {name}"))
}

struct Options {
    path: String,
    size: [u32; 2],
    /// Meters that the picture is high, without perspective.
    flat: Option<f32>,
    from: Option<[f32; 3]>,
    settings: ViewSettings,
    /// Pictures to measure the time with.
    count: u32,
}

fn options() -> Result<Options, String> {
    let mut options = Options {
        path: "studio.png".into(),
        size: [1280, 800],
        flat: None,
        from: None,
        settings: ViewSettings::default(),
        count: 4,
    };
    for argument in std::env::args().skip(1) {
        let Some((key, value)) = argument.split_once('=') else {
            options.path = argument;
            continue;
        };
        let number = || value.parse::<f32>().map_err(|e| format!("{argument}: {e}"));
        let settings = &mut options.settings;
        match key {
            "shading" => settings.shading = named(&SHADINGS, value)?,
            "tone" => settings.tone_map = named(&TONE_MAPS, value)?,
            "exposure" => settings.exposure = number()?,
            "environment" => settings.environment = number()?,
            "turn" => settings.environment_turn = number()?,
            "background" => settings.background = number()? > 0.0,
            "blur" => settings.background_blur = number()?,
            "wireframe" => settings.wireframe = number()? > 0.0,
            "grid" => settings.grid = number()? > 0.0,
            "shadows" => settings.shadows = number()? > 0.0,
            "softness" => settings.shadow_softness = number()?,
            "occlusion" => settings.occlusion = number()?,
            "bloom" => settings.bloom = number()?,
            "samples" => settings.samples = number()? as u32,
            "fxaa" => settings.fxaa = number()? > 0.0,
            "count" => options.count = number()? as u32,
            "width" => options.size[0] = number()? as u32,
            "height" => options.size[1] = number()? as u32,
            "flat" => options.flat = Some(number()?),
            "from" => {
                let mut parts = value.split(',').map(str::parse);
                let mut next = || match parts.next() {
                    Some(Ok(v)) => Ok(v),
                    _ => Err(format!("{argument}: three numbers like 1,2,3 expected")),
                };
                options.from = Some([next()?, next()?, next()?]);
            }
            _ => return Err(format!("unknown option {key}")),
        }
    }
    Ok(options)
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let options = options()?;
    let [width, height] = options.size;
    let mut renderer = render::block_on(StudioRenderer::headless(width, height))?;
    renderer.set_sky(1024, 512, &scene::sky(1024, 512));
    let scene = scene::Scene::new(&mut renderer);
    let mut frame = scene.frame(width, height, options.settings);
    if let Some(from) = options.from {
        frame.eye.position = from;
    }
    if let Some(meters) = options.flat {
        frame.eye.orthographic = true;
        frame.eye.height = meters;
    }
    let mut report = renderer.draw(&frame)?;
    let start = std::time::Instant::now();
    for _ in 0..options.count {
        report = renderer.draw(&frame)?;
        render::block_on(renderer.read_pixels()?)?;
    }
    let picture = render::block_on(renderer.read_pixels()?)?;
    std::fs::write(
        &options.path,
        png::encode(picture.width, picture.height, &picture.rgba),
    )?;
    println!(
        "{} on {}: {report:?}, {:.1} ms per picture with reading back",
        renderer.backend(),
        renderer.adapter(),
        start.elapsed().as_secs_f32() * 1000.0 / options.count.max(1) as f32
    );
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
