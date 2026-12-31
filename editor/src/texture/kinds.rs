//! The kinds of textures, with the controls and the usual values of each one.

/// Key, label, smallest, largest and step.
pub type Knob = (&'static str, &'static str, f32, f32, f32);

const SEED: Knob = ("seed", "Seed", 0.0, 9999.0, 1.0);
const DETAIL: Knob = ("detail", "Detail", 1.0, 8.0, 1.0);
const GAIN: Knob = ("gain", "Fine layers", 0.2, 0.9, 0.01);
const WARP: Knob = ("warp", "Bend", 0.0, 2.0, 0.01);
const CONTRAST: Knob = ("contrast", "Contrast", 0.0, 2.0, 0.01);
const WEAR: Knob = ("wear", "Wear", 0.0, 1.0, 0.01);
const SMOOTHEST: Knob = ("roughness.0", "Smoothest", 0.0, 1.0, 0.01);
const ROUGHEST: Knob = ("roughness.1", "Roughest", 0.0, 1.0, 0.01);
const METALLIC: Knob = ("metallic", "Metal", 0.0, 1.0, 0.01);
const BUMP: Knob = ("bump", "Bumps", 0.0, 2.0, 0.01);

const fn scale(label: &'static str, most: f32) -> Knob {
    ("scale", label, 1.0, most, 1.0)
}

/// What a texture is made of, and its usual values.
pub struct Kind {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub decal: bool,
    /// Values and labels.
    pub styles: &'static [(&'static str, &'static str)],
    pub knobs: &'static [Knob],
    /// Label and value of each color.
    pub colors: &'static [(&'static str, &'static str)],
    /// Label of the switch that keeps only the marks.
    pub transparent: Option<&'static str>,
    /// Usual values: scale, detail, gain, warp, contrast, wear.
    pub shape: [f32; 6],
    /// Usual values: smoothest, roughest, metal, bumps.
    pub surface: [f32; 4],
}

/// Looks of noise.
const NOISES: &[(&str, &str)] = &[
    ("layers", "Layers"),
    ("ridged", "Ridges"),
    ("billow", "Billows"),
    ("warped", "Warped twice"),
    ("cells", "Cells"),
    ("cracks", "Cell borders"),
    ("sparse", "Waves"),
    ("curl", "Swirls"),
];
const ROWS: &[(&str, &str)] = &[("running", "Shifted"), ("stacked", "Stacked")];

pub const KINDS: &[Kind] = &[
    Kind {
        id: "checker",
        label: "Checker",
        icon: "grid",
        decal: false,
        styles: &[],
        knobs: &[SEED, ("scale", "Squares", 2.0, 64.0, 2.0), CONTRAST],
        colors: &[("Light", "#d9dde3"), ("Dark", "#3b4252")],
        transparent: None,
        shape: [8.0, 4.0, 0.5, 0.0, 0.5, 0.0],
        surface: [0.35, 0.55, 0.0, 0.3],
    },
    Kind {
        id: "noise",
        label: "Noise",
        icon: "noise",
        decal: false,
        styles: NOISES,
        knobs: &[SEED, scale("Size", 32.0), DETAIL, GAIN, WARP, CONTRAST],
        colors: &[
            ("Low", "#1d2b53"),
            ("Middle", "#3f7cac"),
            ("High", "#e8eef2"),
        ],
        transparent: None,
        shape: [4.0, 6.0, 0.5, 0.3, 1.0, 0.0],
        surface: [0.4, 0.8, 0.0, 0.8],
    },
    Kind {
        id: "clouds",
        label: "Clouds",
        icon: "sky",
        decal: false,
        styles: &[],
        knobs: &[SEED, scale("Clouds", 16.0), DETAIL, GAIN, WARP, CONTRAST],
        colors: &[
            ("Sky", "#4f8fd6"),
            ("Shade", "#aebccd"),
            ("Light", "#ffffff"),
        ],
        transparent: None,
        shape: [3.0, 7.0, 0.55, 0.5, 1.0, 0.0],
        surface: [0.9, 1.0, 0.0, 0.0],
    },
    Kind {
        id: "marble",
        label: "Marble",
        icon: "marble",
        decal: false,
        styles: &[],
        knobs: &[SEED, scale("Veins", 12.0), DETAIL, GAIN, WARP, CONTRAST],
        colors: &[
            ("Stone", "#eeece8"),
            ("Veins", "#5b6068"),
            ("Second veins", "#b89a6a"),
        ],
        transparent: None,
        shape: [2.0, 6.0, 0.5, 1.0, 1.0, 0.0],
        surface: [0.08, 0.22, 0.0, 0.05],
    },
    Kind {
        id: "wood",
        label: "Wood",
        icon: "wood",
        decal: false,
        styles: &[("boards", "Boards"), ("veneer", "One piece")],
        knobs: &[SEED, scale("Boards", 16.0), DETAIL, WARP, CONTRAST],
        colors: &[("Light wood", "#b98550"), ("Dark wood", "#6b4022")],
        transparent: None,
        shape: [4.0, 5.0, 0.5, 1.0, 1.0, 0.0],
        surface: [0.42, 0.7, 0.0, 0.7],
    },
    Kind {
        id: "brick",
        label: "Bricks",
        icon: "brick",
        decal: false,
        styles: ROWS,
        knobs: &[SEED, scale("Bricks", 12.0), DETAIL, WARP, CONTRAST],
        colors: &[
            ("Bricks", "#a8482f"),
            ("Burnt bricks", "#6e2c22"),
            ("Mortar", "#b9b1a4"),
        ],
        transparent: None,
        shape: [4.0, 5.0, 0.55, 0.5, 1.0, 0.0],
        surface: [0.72, 0.95, 0.0, 1.0],
    },
    Kind {
        id: "tiles",
        label: "Tiles",
        icon: "rectangle",
        decal: false,
        styles: &[
            ("plain", "Mixed"),
            ("checker", "Checker"),
            ("running", "Shifted"),
        ],
        knobs: &[SEED, scale("Tiles", 24.0), WARP, CONTRAST],
        colors: &[
            ("Tiles", "#e6ebee"),
            ("Other tiles", "#5f93a8"),
            ("Grout", "#8b8f90"),
        ],
        transparent: None,
        shape: [6.0, 4.0, 0.5, 0.3, 0.6, 0.0],
        surface: [0.08, 0.9, 0.0, 0.8],
    },
    Kind {
        id: "concrete",
        label: "Concrete",
        icon: "concrete",
        decal: false,
        styles: &[],
        knobs: &[
            SEED,
            scale("Stains", 12.0),
            DETAIL,
            GAIN,
            CONTRAST,
            ("wear", "Holes", 0.0, 1.0, 0.01),
        ],
        colors: &[("Light", "#b5b4af"), ("Dark", "#7d7c78")],
        transparent: None,
        shape: [3.0, 7.0, 0.6, 0.0, 1.0, 0.35],
        surface: [0.72, 0.95, 0.0, 0.7],
    },
    Kind {
        id: "rust",
        label: "Rust",
        icon: "rust",
        decal: false,
        styles: &[],
        knobs: &[
            SEED,
            scale("Spots", 12.0),
            DETAIL,
            GAIN,
            WARP,
            ("wear", "Rust", 0.0, 1.0, 0.01),
        ],
        colors: &[
            ("Metal", "#8d9296"),
            ("Rust", "#b1521c"),
            ("Old rust", "#43210f"),
        ],
        transparent: None,
        shape: [3.0, 7.0, 0.58, 0.6, 1.0, 0.55],
        surface: [0.32, 0.95, 1.0, 1.0],
    },
    Kind {
        id: "brushed-metal",
        label: "Brushed metal",
        icon: "metal",
        decal: false,
        styles: &[],
        knobs: &[SEED, scale("Fineness", 16.0), DETAIL, CONTRAST],
        colors: &[("Metal", "#c3c7cb")],
        transparent: None,
        shape: [3.0, 5.0, 0.7, 0.0, 1.0, 0.0],
        surface: [0.22, 0.46, 1.0, 0.25],
    },
    Kind {
        id: "fabric",
        label: "Fabric",
        icon: "fabric",
        decal: false,
        styles: &[
            ("plain", "Plain weave"),
            ("twill", "Twill"),
            ("satin", "Satin"),
        ],
        knobs: &[SEED, ("scale", "Threads", 8.0, 128.0, 1.0), CONTRAST],
        colors: &[("Lengthwise", "#3d5a80"), ("Crosswise", "#98b6cf")],
        transparent: None,
        shape: [48.0, 4.0, 0.5, 0.0, 1.0, 0.0],
        surface: [0.78, 0.98, 0.0, 1.0],
    },
    Kind {
        id: "leather",
        label: "Leather",
        icon: "leather",
        decal: false,
        styles: &[],
        knobs: &[
            SEED,
            ("scale", "Grain", 6.0, 64.0, 1.0),
            DETAIL,
            WARP,
            CONTRAST,
        ],
        colors: &[("Leather", "#7a4527"), ("Creases", "#2e170c")],
        transparent: None,
        shape: [26.0, 4.0, 0.5, 0.6, 1.0, 0.0],
        surface: [0.42, 0.72, 0.0, 0.8],
    },
    Kind {
        id: "camouflage",
        label: "Camouflage",
        icon: "island",
        decal: false,
        styles: &[],
        knobs: &[SEED, scale("Spots", 16.0), DETAIL, GAIN, WARP],
        colors: &[
            ("Ground", "#8a8a5c"),
            ("Leaves", "#4e5f35"),
            ("Earth", "#5a4530"),
            ("Shadow", "#23261d"),
        ],
        transparent: None,
        shape: [4.0, 3.0, 0.45, 0.7, 1.0, 0.0],
        surface: [0.8, 0.95, 0.0, 0.4],
    },
    Kind {
        id: "cracks",
        label: "Cracks",
        icon: "fracture",
        decal: false,
        styles: &[],
        knobs: &[
            SEED,
            scale("Pieces", 24.0),
            DETAIL,
            WARP,
            CONTRAST,
            ("wear", "Width", 0.0, 1.0, 0.01),
        ],
        colors: &[
            ("Ground", "#b49a78"),
            ("Other pieces", "#947a5b"),
            ("Cracks", "#2f2419"),
        ],
        transparent: Some("Only the cracks"),
        shape: [6.0, 5.0, 0.55, 0.7, 1.0, 0.35],
        surface: [0.78, 0.98, 0.0, 1.0],
    },
    Kind {
        id: "hexagons",
        label: "Hexagons",
        icon: "polygon",
        decal: false,
        styles: &[],
        knobs: &[SEED, ("scale", "Hexagons", 2.0, 32.0, 1.0), CONTRAST],
        colors: &[
            ("Plates", "#39424e"),
            ("Other plates", "#2fa8c9"),
            ("Gaps", "#12161b"),
        ],
        transparent: None,
        shape: [8.0, 4.0, 0.5, 0.0, 0.7, 0.0],
        surface: [0.28, 0.85, 0.35, 0.9],
    },
    Kind {
        id: "scratches",
        label: "Scratches",
        icon: "wear",
        decal: false,
        styles: &[("random", "Everywhere"), ("one-way", "One way")],
        knobs: &[
            SEED,
            scale("Fineness", 16.0),
            CONTRAST,
            ("wear", "Scratches", 0.0, 1.0, 0.01),
        ],
        colors: &[("Paint", "#2c4a6e"), ("Scratches", "#c9ced3")],
        transparent: Some("Only the scratches"),
        shape: [5.0, 4.0, 0.5, 0.0, 1.0, 0.4],
        surface: [0.24, 0.6, 0.0, 0.6],
    },
    Kind {
        id: "hazard-stripes",
        label: "Hazard stripes",
        icon: "warning",
        decal: true,
        styles: &[],
        knobs: &[SEED, scale("Stripes", 16.0), WEAR],
        colors: &[("Stripes", "#f5c211"), ("Gaps", "#17181a")],
        transparent: None,
        shape: [4.0, 5.0, 0.6, 0.0, 1.0, 0.25],
        surface: [0.4, 0.75, 0.0, 0.3],
    },
    Kind {
        id: "warning",
        label: "Warning sign",
        icon: "warning",
        decal: true,
        styles: &[],
        knobs: &[SEED, WEAR],
        colors: &[("Sign", "#f9c80e"), ("Symbol", "#141414")],
        transparent: None,
        shape: [1.0, 5.0, 0.6, 0.0, 1.0, 0.1],
        surface: [0.3, 0.6, 0.0, 0.3],
    },
    Kind {
        id: "arrow",
        label: "Arrow",
        icon: "chevron-right",
        decal: true,
        styles: &[("straight", "Straight"), ("turn", "Turn")],
        knobs: &[SEED, WEAR],
        colors: &[("Arrow", "#f2f2ee")],
        transparent: None,
        shape: [1.0, 5.0, 0.6, 0.0, 1.0, 0.3],
        surface: [0.55, 0.85, 0.0, 0.3],
    },
    Kind {
        id: "number",
        label: "Number",
        icon: "decal",
        decal: true,
        styles: &[("disc", "On a disc"), ("plain", "Digits only")],
        knobs: &[SEED, ("number", "Number", 0.0, 99.0, 1.0), WEAR],
        colors: &[("Digits", "#15181c"), ("Disc", "#f7f7f5")],
        transparent: None,
        shape: [1.0, 5.0, 0.6, 0.0, 1.0, 0.1],
        surface: [0.3, 0.6, 0.0, 0.2],
    },
    Kind {
        id: "logo",
        label: "Dimension",
        icon: "cube",
        decal: true,
        styles: &[],
        knobs: &[SEED, WEAR],
        colors: &[
            ("Top", "#7dd3fc"),
            ("Left", "#2563eb"),
            ("Right", "#fb923c"),
        ],
        transparent: None,
        shape: [1.0, 5.0, 0.6, 0.0, 1.0, 0.0],
        surface: [0.25, 0.55, 0.0, 0.2],
    },
    Kind {
        id: "grunge",
        label: "Dirt",
        icon: "paint",
        decal: true,
        styles: &[],
        knobs: &[
            SEED,
            scale("Spots", 16.0),
            DETAIL,
            GAIN,
            WARP,
            ("wear", "Dirt", 0.0, 1.0, 0.01),
        ],
        colors: &[("Dirt", "#2b231a"), ("Dust", "#6d5f4d")],
        transparent: None,
        shape: [4.0, 7.0, 0.62, 0.7, 1.0, 0.5],
        surface: [0.8, 1.0, 0.0, 0.3],
    },
];

pub fn kind(id: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|kind| kind.id == id)
}

pub fn knobs(kind: &'static Kind) -> impl Iterator<Item = &'static Knob> {
    kind.knobs
        .iter()
        .chain(&[SMOOTHEST, ROUGHEST, METALLIC, BUMP])
}
