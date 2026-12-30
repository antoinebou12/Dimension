//! Textures made of noise: wood, stone, metal, cloth, and signs for decals.
//!
//! A [`Recipe`] is small enough for a scene file. It describes its own controls, checks its numbers,
//! and bakes three maps for a material as in glTF.

mod bake;
mod grain;
mod kinds;
mod made;
mod marks;
mod natural;

use crate::space::{Choice, Field};
use exchange::stage::Texture;
use kinds::{KINDS, Kind, kind, knobs};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// What to bake. Reading one from JSON fills the gaps with the usual values of its kind, and fails
/// if a number is out of its range.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Value", into = "Value")]
pub struct Recipe {
    pub kind: String,
    /// One of the choices of the kind, or nothing.
    pub style: String,
    pub seed: u32,
    /// Boards, bricks, threads and so on from one side to the other.
    pub scale: f32,
    /// Layers of noise.
    pub detail: u32,
    /// How strong the fine layers are.
    pub gain: f32,
    /// How much noise bends the pattern.
    pub warp: f32,
    pub contrast: f32,
    /// Share that is rusty, scratched or chipped off.
    pub wear: f32,
    /// What the sign with a number shows.
    pub number: u32,
    /// Keeps only the cracks or scratches, for a decal.
    pub transparent: bool,
    /// `#rrggbb`, as many as the kind has.
    pub colors: Vec<String>,
    /// Smoothest and roughest spot.
    pub roughness: [f32; 2],
    pub metallic: f32,
    pub bump: f32,
}

/// The maps of a material. `orm` has occlusion, roughness and metal in red, green and blue.
#[derive(Clone, Debug, PartialEq)]
pub struct Maps {
    pub base: Texture,
    pub normal: Texture,
    pub orm: Texture,
}

/// A kind of texture for the page: how to show it, and the controls of its recipe.
#[derive(Clone, Debug, Serialize)]
pub struct TextureKind {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    /// Whether it is a sign with a transparent background, which does not repeat.
    pub decal: bool,
    pub recipe: Recipe,
    pub fields: Vec<Field>,
}

/// All kinds with their controls, for the catalog of the page.
pub fn catalog() -> Vec<TextureKind> {
    let recipes = KINDS
        .iter()
        .filter_map(|kind| Some((kind, Recipe::preset(kind.id)?)));
    let entry = |(kind, recipe): (&Kind, Recipe)| TextureKind {
        id: kind.id,
        label: kind.label,
        icon: kind.icon,
        decal: kind.decal,
        fields: recipe.fields(),
        recipe,
    };
    recipes.map(entry).collect()
}

impl Default for Recipe {
    fn default() -> Self {
        Self::usual(&KINDS[1])
    }
}

impl Recipe {
    /// The usual values of a kind, or nothing if there is no such kind.
    pub fn preset(id: &str) -> Option<Self> {
        kind(id).map(Self::usual)
    }

    fn usual(kind: &Kind) -> Self {
        let [scale, detail, gain, warp, contrast, wear] = kind.shape;
        let [smoothest, roughest, metallic, bump] = kind.surface;
        Self {
            kind: kind.id.into(),
            style: kind.styles.first().map_or("", |style| style.0).into(),
            seed: 1,
            scale,
            detail: detail as u32,
            gain,
            warp,
            contrast,
            wear,
            number: 7,
            transparent: false,
            colors: kind.colors.iter().map(|color| color.1.into()).collect(),
            roughness: [smoothest, roughest],
            metallic,
            bump,
        }
    }

    /// Bakes the maps. `size` is the width and height in pixels, from 8 to 2048.
    pub fn bake(&self, size: u32) -> Maps {
        let mut recipe = self.clone();
        recipe.sanitize();
        bake::bake(&recipe, size.clamp(8, 2048))
    }

    /// Only the colors as RGBA, for previews.
    pub fn preview(&self, size: u32) -> Vec<u8> {
        let mut recipe = self.clone();
        recipe.sanitize();
        bake::colors(&recipe, size.clamp(8, 2048))
    }

    /// Brings values that were set in Rust into their ranges.
    pub fn sanitize(&mut self) {
        let kind = kind(&self.kind).unwrap_or(&KINDS[1]);
        let usual = Self::usual(kind);
        self.kind.clone_from(&usual.kind);
        if !kind.styles.iter().any(|style| style.0 == self.style) {
            self.style.clone_from(&usual.style);
        }
        self.colors.truncate(usual.colors.len());
        for (i, color) in usual.colors.iter().enumerate() {
            match self.colors.get_mut(i) {
                None => self.colors.push(color.clone()),
                Some(own) if grain::color(own).is_none() => own.clone_from(color),
                Some(_) => {}
            }
        }
        for &(key, _, low, high, _) in knobs(kind) {
            let value = self.number_at(key);
            let value = if value.is_finite() {
                value
            } else {
                usual.number_at(key)
            };
            self.put_number(key, value.clamp(low, high));
        }
    }

    /// Changes one value by its path, such as `scale` or `colors.0`.
    pub fn set(&mut self, path: &str, value: &Value) -> Result<(), String> {
        let kind = kind(&self.kind).ok_or_else(|| format!("kind: “{}” is unknown", self.kind))?;
        if let Some(index) = path.strip_prefix("colors.") {
            let color = index
                .parse()
                .ok()
                .and_then(|index: usize| self.colors.get_mut(index));
            let color = color.ok_or_else(|| format!("{path} does not exist"))?;
            let text = value.as_str().filter(|text| grain::color(text).is_some());
            *color = text
                .ok_or_else(|| format!("{path}: {value} is not a color like #3b82f6"))?
                .into();
            return Ok(());
        }
        match path {
            "colors" | "roughness" => {
                let count = if path == "colors" {
                    self.colors.len()
                } else {
                    2
                };
                let list = value.as_array().filter(|list| list.len() == count);
                let list =
                    list.ok_or_else(|| format!("{path} needs a list with {count} values"))?;
                for (i, value) in list.iter().enumerate() {
                    self.set(&format!("{path}.{i}"), value)?;
                }
            }
            "style" => {
                let names: Vec<&str> = kind.styles.iter().map(|style| style.0).collect();
                let style = value.as_str().filter(|style| names.contains(style));
                let error = || format!("style: {value} is not one of: {}", names.join(", "));
                self.style = style.ok_or_else(error)?.into();
            }
            "transparent" => {
                let error = || format!("transparent: {value} is not true or false");
                self.transparent = value.as_bool().ok_or_else(error)?;
            }
            _ => {
                let knob = knobs(kind).find(|knob| knob.0 == path);
                let error = || format!("{path} is not a value of the texture “{}”", self.kind);
                let &(key, _, low, high, _) = knob.ok_or_else(error)?;
                let number = value
                    .as_f64()
                    .ok_or_else(|| format!("{path}: {value} is not a number"))?;
                if !(f64::from(low)..=f64::from(high)).contains(&number) {
                    return Err(format!("{path}: {value} is not between {low} and {high}"));
                }
                if matches!(key, "seed" | "detail" | "number") && number.fract() != 0.0 {
                    return Err(format!("{path}: {value} is not a whole number"));
                }
                self.put_number(key, number as f32);
            }
        }
        Ok(())
    }

    fn rgb<const N: usize>(&self) -> [grain::Rgb; N] {
        let color = |i| {
            self.colors
                .get(i)
                .and_then(|text: &String| grain::color(text))
        };
        std::array::from_fn(|i| color(i).unwrap_or([128.0; 3]))
    }

    /// The scale as a whole number, because only that repeats without a seam.
    fn count(&self) -> i32 {
        self.scale.round().max(1.0) as i32
    }

    /// The controls of this recipe. The path of a field is the way to its value in the JSON.
    pub fn fields(&self) -> Vec<Field> {
        let Some(kind) = kind(&self.kind) else {
            return Vec::new();
        };
        let usual = Self::usual(kind);
        let mut fields = Vec::new();
        if !kind.styles.is_empty() {
            let choice = |&(value, label): &(&str, &str)| Choice {
                value: value.into(),
                label: label.into(),
                ..Choice::default()
            };
            fields.push(Field {
                path: "style".into(),
                label: "Style",
                kind: "choice",
                value: json!(self.style),
                default: Some(json!(usual.style)),
                options: kind.styles.iter().map(choice).collect(),
                ..Field::default()
            });
        }
        for (i, (label, color)) in kind.colors.iter().enumerate() {
            fields.push(Field {
                path: format!("colors.{i}"),
                label,
                kind: "color",
                value: json!(self.colors.get(i)),
                default: Some(json!(color)),
                ..Field::default()
            });
        }
        for &(key, label, min, max, step) in knobs(kind) {
            fields.push(Field {
                path: key.into(),
                label,
                kind: "slider",
                value: self.json_at(key),
                default: Some(usual.json_at(key)),
                min: Some(min),
                max: Some(max),
                step: Some(step),
                ..Field::default()
            });
        }
        if let Some(label) = kind.transparent {
            fields.push(Field {
                path: "transparent".into(),
                label,
                kind: "toggle",
                value: json!(self.transparent),
                default: Some(json!(false)),
                hint: "For a decal",
                ..Field::default()
            });
        }
        fields
    }

    fn number_at(&self, key: &str) -> f32 {
        match key {
            "seed" => self.seed as f32,
            "scale" => self.scale,
            "detail" => self.detail as f32,
            "gain" => self.gain,
            "warp" => self.warp,
            "contrast" => self.contrast,
            "wear" => self.wear,
            "number" => self.number as f32,
            "roughness.0" => self.roughness[0],
            "roughness.1" => self.roughness[1],
            "metallic" => self.metallic,
            _ => self.bump,
        }
    }

    fn put_number(&mut self, key: &str, value: f32) {
        match key {
            "seed" => self.seed = value as u32,
            "scale" => self.scale = value,
            "detail" => self.detail = value as u32,
            "gain" => self.gain = value,
            "warp" => self.warp = value,
            "contrast" => self.contrast = value,
            "wear" => self.wear = value,
            "number" => self.number = value as u32,
            "roughness.0" => self.roughness[0] = value,
            "roughness.1" => self.roughness[1] = value,
            "metallic" => self.metallic = value,
            _ => self.bump = value,
        }
    }

    /// A number without the noise in the last digits that comes from 32 bits.
    fn json_at(&self, key: &str) -> Value {
        let value = self.number_at(key);
        if value.fract() == 0.0 {
            json!(value as i64)
        } else {
            json!(value.to_string().parse::<f64>().unwrap_or(0.0))
        }
    }
}

impl TryFrom<Value> for Recipe {
    type Error = String;

    fn try_from(json: Value) -> Result<Self, String> {
        let id = json["kind"]
            .as_str()
            .ok_or("a texture needs a kind, such as “wood”")?;
        let mut recipe =
            Self::preset(id).ok_or_else(|| format!("kind: there is no texture “{id}”"))?;
        for (path, value) in json.as_object().into_iter().flatten() {
            if path != "kind" {
                recipe.set(path, value)?;
            }
        }
        Ok(recipe)
    }
}

/// Only the values that the kind uses.
impl From<Recipe> for Value {
    fn from(recipe: Recipe) -> Self {
        let mut json = Map::new();
        json.insert("kind".into(), recipe.kind.clone().into());
        let Some(kind) = kind(&recipe.kind) else {
            return json.into();
        };
        if !kind.styles.is_empty() {
            json.insert("style".into(), recipe.style.clone().into());
        }
        for (key, ..) in kind.knobs {
            json.insert((*key).into(), recipe.json_at(key));
        }
        json.insert("colors".into(), json!(recipe.colors));
        let roughness = ["roughness.0", "roughness.1"].map(|key| recipe.json_at(key));
        json.insert("roughness".into(), json!(roughness));
        json.insert("metallic".into(), recipe.json_at("metallic"));
        json.insert("bump".into(), recipe.json_at("bump"));
        if kind.transparent.is_some() {
            json.insert("transparent".into(), recipe.transparent.into());
        }
        json.into()
    }
}
