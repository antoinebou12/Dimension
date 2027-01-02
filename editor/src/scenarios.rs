//! Scenarios: stored scenes that show one thing, and that a test checks. The demo scenes are apart
//! from them, in `solid/scenes.rs` and `flat/scenes.rs`.
//!
//! The calls in `mcp/calls/<id>.json` build a scenario. A new one needs its calls, a line in
//! [`SCENARIOS`] and a test in `tests/scenarios.rs`, which also writes the scene file.

use crate::flat::Flat;
use crate::solid::Solid;
use crate::space::{CatalogItem, Space};
use parse::json::Value;

pub struct Scenario {
    pub item: CatalogItem,
    pub space: &'static str,
    /// The scene file.
    pub text: &'static str,
}

macro_rules! scenarios {
    ($($space:ident $id:literal $icon:literal $label:literal $hint:literal)*) => {
        &[$(Scenario {
            item: CatalogItem::new($id, $label, $icon, $hint),
            space: $space::NAME,
            text: include_str!(concat!("../scenarios/", $id, ".dimension.json")),
        }),*]
    };
}

#[rustfmt::skip]
pub const SCENARIOS: &[Scenario] = scenarios![
    Solid "arm-pick-path" "robot" "Table to table" "A magnetic gripper carries a steel crate from the right table to the left one"
    Solid "cans-and-balls" "cylinder" "Balls and cans" "Three balls fly at a pyramid of empty cans"
    Solid "gpu-box-stack" "cube" "GPU box stack" "Choose Simulation > Play on GPU to knock over six boxes with a ball"
    Solid "domino-curve" "dominoes" "Domino curve" "One push goes through 24 dominoes"
    Solid "lava-valley" "lava" "Lava valley" "Lava gets thicker while it runs down a valley to the water"
    Solid "magnetic-lift" "magnet" "Magnetic lift" "Two magnets pull with 150 N each. Only the lighter one stays on the iron plate."
    Solid "sheet-over-ball" "sheet" "Sheet over a ball" "A sheet of tetrahedra bends around a ball"
    Solid "ragdoll-drop" "robot" "Ragdoll drop" "A beam catches one leg as the figure falls"
    Solid "motor-crank" "motor" "Motor crank" "A motor turns a crank once every two seconds"
    Solid "stairs-fall" "stairs" "Fall down the stairs" "Eleven body parts with ball joints and no muscles"
    Solid "three-materials" "ramp" "Three materials" "Ice and wood slide on 25°, rubber stays"
    Solid "rolling-race" "speed" "Rolling race" "The more of its mass is far from the axis, the later it comes"
    Solid "glass-and-oak" "fracture" "Glass and oak" "The same ball breaks one and not the other"
    Solid "liquid-race" "honey" "Four liquids" "Water, oil, honey and ketchup on one slope"
    Solid "drawing-styles" "knot" "Eight styles" "Each object has a drawing style of its own"
    Solid "boulder-volcano" "mountain" "Volcano boulders" "Stones with 6 to 20 faces, a cloud and fog"
    Solid "asymmetric-friction-race" "friction" "One-way friction" "Two sliders with bristles"
    Solid "muscle-runner-gallery" "robot" "Muscle gallery" "A figure between two pillars"
    Solid "stiff-urdf-pick-place" "robot" "URDF arm, old file" "An older scene file: a stiff arm follows a path over a crate and a pedestal"
    Solid "voxel-csg-soft-drop" "tetra" "Carved jelly" "A carved solid that became soft"
    Flat "float-or-sink" "water" "Float or sink" "Cork, pine, oak and stone in water"
    Flat "gear-ratio" "gear" "Gears and teeth" "12, 24 and 36 teeth: full, half and a third of the speed"
    Flat "pendulum-wave" "timeline" "Pendulum wave" "Nine pendulums drift apart and meet again after 30 s"
    Flat "stone-arch" "arch" "Arch without mortar" "Seven stones hold each other up"
    Flat "catapult" "bricks" "Catapult" "A heavy weight throws a stone at a tower"
];

impl Scenario {
    pub fn scene(&self) -> Result<Value, String> {
        parse::json::from_str(self.text).map_err(|e| format!("{}: {e}", self.item.id))
    }
}

pub fn find(id: &str, space: Option<&str>) -> Option<&'static Scenario> {
    let mut all = SCENARIOS.iter();
    all.find(|s| s.item.id == id && space.is_none_or(|space| space == s.space))
}
