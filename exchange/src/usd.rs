//! Universal Scene Description as text (USDA), or as one package with its textures (USDZ).
//!
//! Pixar, *OpenUSD*, with the schemas `UsdGeom`, `UsdShade`, `UsdPreviewSurface`, `UsdLux` and
//! `UsdPhysics`, and the *Usdz File Format Specification*.

use crate::check::check;
use crate::keys::{keep_changes, keep_places, keep_shapes, keep_turns, short_way};
use crate::pose::{Affine, Motion, Quat, Smoothing, camera_rotation, dot, unit, wide};
use crate::stage::{Body, LightKind, Material, Mesh, Node, Shape, Stage, Track};
use crate::zip::zip_aligned;
use crate::{ExchangeError, encode_exr, encode_png};
use std::collections::{BTreeMap, HashSet};
use std::fmt::{Display, Write};

/// Writes a scene as text. The pictures that it names come from [`usd_pictures`].
pub fn write_usda(stage: &Stage) -> Result<String, ExchangeError> {
    check(stage)?;
    let mut writer = Writer::new(stage);
    writer.scene();
    Ok(writer.text)
}

/// Writes a scene with its pictures as one package without compression.
pub fn write_usdz(stage: &Stage) -> Result<Vec<u8>, ExchangeError> {
    let scene = write_usda(stage)?.into_bytes();
    let mut files = vec![("scene.usda".to_owned(), scene)];
    files.extend(usd_pictures(stage)?);
    zip_aligned(&files, 64)
}

/// Names and bytes of the pictures that the scene uses: PNG for materials, EXR for the sky.
pub fn usd_pictures(stage: &Stage) -> Result<Vec<(String, Vec<u8>)>, ExchangeError> {
    check(stage)?;
    let used: HashSet<usize> = (used_materials(stage).keys().flatten())
        .flat_map(|&i| {
            let material = &stage.materials[i];
            [material.base_map, material.normal_map, material.orm_map]
        })
        .flatten()
        .collect();
    let textures = stage.textures.iter().enumerate();
    let mut files: Vec<_> = textures
        .filter(|(i, _)| used.contains(i))
        .map(|(i, texture)| {
            let png = encode_png(texture.width, texture.height, &texture.rgba);
            (picture_name(stage, i), png)
        })
        .collect();
    if let Some(sky) = stage.environment.as_ref().filter(|sky| !sky.rgb.is_empty()) {
        let exr = encode_exr(sky.width, sky.height, &sky.rgb);
        files.push(("textures/sky.exr".into(), exr));
    }
    Ok(files)
}

fn picture_name(stage: &Stage, index: usize) -> String {
    format!(
        "textures/{index}_{}.png",
        identifier(&stage.textures[index].name)
    )
}

/// Materials of all nodes with a mesh. `None` is the usual one.
fn used_materials(stage: &Stage) -> BTreeMap<Option<usize>, String> {
    let nodes = stage.nodes.iter().filter(|node| node.mesh.is_some());
    let mut names = Names::default();
    let mut used: BTreeMap<_, _> = nodes.map(|node| (node.material, String::new())).collect();
    for (index, name) in &mut used {
        *name = names.unique(index.map_or("Default", |i| &stage.materials[i].name));
    }
    used
}

/// Letters, digits and underscores, and no digit in front.
fn identifier(name: &str) -> String {
    let allowed = |c: char| if c.is_ascii_alphanumeric() { c } else { '_' };
    let name: String = name.trim().chars().map(allowed).collect();
    match name.chars().next() {
        None => "Object".into(),
        Some(first) if first.is_ascii_digit() => format!("_{name}"),
        Some(_) => name,
    }
}

/// The names in one place of the tree, where no two may be equal.
#[derive(Default)]
struct Names(HashSet<String>);

impl Names {
    fn unique(&mut self, name: &str) -> String {
        let base = identifier(name);
        let mut name = base.clone();
        let mut count = 2;
        while !self.0.insert(name.clone()) {
            name = format!("{base}_{count}");
            count += 1;
        }
        name
    }
}

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn tuple(numbers: &[impl Display]) -> String {
    let numbers: Vec<String> = numbers.iter().map(ToString::to_string).collect();
    format!("({})", numbers.join(", "))
}

fn list<T>(items: impl IntoIterator<Item = T>, show: impl Fn(T) -> String) -> String {
    let items: Vec<String> = items.into_iter().map(show).collect();
    format!("[{}]", items.join(", "))
}

/// A quaternion in USD starts with the real part.
fn quaternion([x, y, z, w]: Quat) -> String {
    tuple(&[w, x, y, z].map(|c| c as f32))
}

fn vectors<const N: usize>(all: &[[f32; N]]) -> String {
    list(all, |v| tuple(v))
}

fn extent(positions: &[[f32; 3]]) -> String {
    let edge = |pick: fn(f32, f32) -> f32| {
        [0, 1, 2].map(|k| positions.iter().map(|p| p[k]).reduce(pick).unwrap_or(0.0))
    };
    vectors(&[edge(f32::min), edge(f32::max)])
}

struct Writer<'a> {
    stage: &'a Stage,
    motion: Motion<'a>,
    /// The time codes of the recording.
    codes: Vec<f32>,
    times: Vec<f32>,
    children: Vec<Vec<usize>>,
    materials: BTreeMap<Option<usize>, String>,
    /// Friction and bounciness as bits, with the name of the material.
    surfaces: BTreeMap<[u32; 2], String>,
    text: String,
    depth: usize,
}

impl<'a> Writer<'a> {
    fn new(stage: &'a Stage) -> Self {
        let motion = Motion::new(stage);
        let times = motion.times();
        let mut children = vec![Vec::new(); stage.nodes.len()];
        for (i, node) in stage.nodes.iter().enumerate() {
            if let Some(parent) = node.parent {
                children[parent].push(i);
            }
        }
        let bodies = stage.nodes.iter().filter_map(solid);
        let surfaces: BTreeMap<_, _> = bodies.map(|body| (surface(body), String::new())).collect();
        let surfaces = surfaces.into_keys().enumerate();
        let rate = rate(&times);
        Self {
            stage,
            motion,
            // A thousandth of a frame hides the rounding of the times.
            codes: times
                .iter()
                .map(|t| (t * rate * 1000.0).round() / 1000.0)
                .collect(),
            times,
            children,
            materials: used_materials(stage),
            surfaces: surfaces
                .map(|(i, key)| (key, format!("Surface_{}", i + 1)))
                .collect(),
            text: String::new(),
            depth: 0,
        }
    }

    fn line(&mut self, text: impl Display) {
        let _ = writeln!(self.text, "{:1$}{text}", "", 4 * self.depth);
    }

    /// Writes a prim with everything that `body` adds.
    fn prim(&mut self, kind: &str, name: &str, facts: &[String], body: impl FnOnce(&mut Self)) {
        if facts.is_empty() {
            self.line(format!("def {kind} \"{name}\""));
        } else {
            self.line(format!("def {kind} \"{name}\" ("));
            for fact in facts {
                self.line(format!("    {fact}"));
            }
            self.line(")");
        }
        self.line("{");
        self.depth += 1;
        body(self);
        self.depth -= 1;
        self.line("}");
    }

    /// Writes the values at some of the recorded times. USD interpolates between them.
    fn samples(&mut self, property: &str, keys: &[usize], value: impl Fn(usize) -> String) {
        if keys.is_empty() {
            return;
        }
        self.line(format!("{property}.timeSamples = {{"));
        for &key in keys {
            self.line(format!("    {}: {},", self.codes[key], value(key)));
        }
        self.line("}");
    }

    fn scene(&mut self) {
        let stage = self.stage;
        self.line("#usda 1.0");
        self.line("(");
        self.line("    defaultPrim = \"World\"");
        self.line("    doc = \"Written by Dimension\"");
        if let Some(last) = self.codes.last() {
            self.line(format!("    endTimeCode = {last}"));
        }
        self.line("    kilogramsPerUnit = 1");
        self.line("    metersPerUnit = 1");
        if !self.codes.is_empty() {
            self.line("    startTimeCode = 0");
            self.line(format!("    timeCodesPerSecond = {}", rate(&self.times)));
        }
        self.line("    upAxis = \"Y\"");
        self.line(")");
        self.line("");

        let label = format!("displayName = {}", quoted(&stage.name));
        self.prim("Xform", "World", &[label], |w| {
            let gravity = wide(stage.gravity);
            let strength = dot(gravity, gravity).sqrt();
            let down = if strength > 0.0 {
                gravity.map(|x| (x / strength) as f32)
            } else {
                [0.0, -1.0, 0.0]
            };
            w.prim("PhysicsScene", "PhysicsScene", &[], |w| {
                w.line(format!(
                    "vector3f physics:gravityDirection = {}",
                    tuple(&down)
                ));
                w.line(format!(
                    "float physics:gravityMagnitude = {}",
                    strength as f32
                ));
            });
            w.looks();
            w.sky();
            w.camera();
            let mut names = Names::default();
            for taken in ["PhysicsScene", "Looks", "Sky", "Camera"] {
                names.unique(taken);
            }
            for (i, _) in stage
                .nodes
                .iter()
                .enumerate()
                .filter(|(_, node)| node.parent.is_none())
            {
                w.node(i, &mut names, false);
            }
        });
    }

    fn looks(&mut self) {
        let stage = self.stage;
        self.prim("Scope", "Looks", &[], |w| {
            for (index, name) in w.materials.clone() {
                let usual = Material::default();
                let material = index.map_or(&usual, |i| &stage.materials[i]);
                let label = format!("displayName = {}", quoted(&material.name));
                let facts = if index.is_some() { vec![label] } else { vec![] };
                w.prim("Material", &name, &facts, |w| w.material(&name, material));
            }
            for ([friction, bounce], name) in w.surfaces.clone() {
                let api = "prepend apiSchemas = [\"PhysicsMaterialAPI\"]".to_owned();
                w.prim("Material", &name, &[api], |w| {
                    let friction = f32::from_bits(friction);
                    w.line(format!("float physics:dynamicFriction = {friction}"));
                    w.line(format!(
                        "float physics:restitution = {}",
                        f32::from_bits(bounce)
                    ));
                    w.line(format!("float physics:staticFriction = {friction}"));
                });
            }
        });
    }

    fn material(&mut self, name: &str, material: &Material) {
        let here = format!("/World/Looks/{name}");
        let [r, g, b, a] = material.base_color;
        let clear = material.base_map.is_some_and(|map| {
            let rgba = &self.stage.textures[map].rgba;
            rgba.iter().skip(3).step_by(4).any(|&alpha| alpha < 255)
        });
        self.line(format!(
            "token outputs:surface.connect = <{here}/Surface.outputs:surface>"
        ));
        self.prim("Shader", "Surface", &[], |w| {
            w.line("uniform token info:id = \"UsdPreviewSurface\"");
            let from =
                |map: &str, channel: &str| format!(".connect = <{here}/{map}.outputs:{channel}>");
            let color = match material.base_map {
                Some(_) => from("Base", "rgb"),
                None => format!(" = {}", tuple(&[r, g, b])),
            };
            w.line(format!("color3f inputs:diffuseColor{color}"));
            let opacity = if clear {
                from("Base", "a")
            } else {
                format!(" = {a}")
            };
            w.line(format!("float inputs:opacity{opacity}"));
            let surface = match material.orm_map {
                Some(_) => ["g", "b"].map(|channel| from("Orm", channel)),
                None => [material.roughness, material.metallic].map(|x| format!(" = {x}")),
            };
            w.line(format!("float inputs:roughness{}", surface[0]));
            w.line(format!("float inputs:metallic{}", surface[1]));
            if material.orm_map.is_some() {
                w.line(format!("float inputs:occlusion{}", from("Orm", "r")));
            }
            if material.normal_map.is_some() {
                w.line(format!("normal3f inputs:normal{}", from("Normal", "rgb")));
            }
            w.line(format!(
                "color3f inputs:emissiveColor = {}",
                tuple(&material.emissive)
            ));
            if material.clearcoat > 0.0 {
                w.line(format!("float inputs:clearcoat = {}", material.clearcoat));
                w.line("float inputs:clearcoatRoughness = 0.05");
            }
            w.line("token outputs:surface");
        });

        let [rough, metal] = [material.roughness, material.metallic];
        let maps = [
            ("Base", material.base_map, "sRGB", [r, g, b, a], [0.0; 4]),
            (
                "Normal",
                material.normal_map,
                "raw",
                [2.0, 2.0, 2.0, 1.0],
                [-1.0, -1.0, -1.0, 0.0],
            ),
            (
                "Orm",
                material.orm_map,
                "raw",
                [1.0, rough, metal, 1.0],
                [0.0; 4],
            ),
        ];
        if maps.iter().all(|map| map.1.is_none()) {
            return;
        }
        self.prim("Shader", "Coordinates", &[], |w| {
            w.line("uniform token info:id = \"UsdPrimvarReader_float2\"");
            w.line("string inputs:varname = \"st\"");
            w.line("float2 outputs:result");
        });
        // The scene counts v from the top and USD from the bottom, so the scale has to start there.
        let [u, v] = material.uv_scale;
        self.prim("Shader", "Scale", &[], |w| {
            w.line("uniform token info:id = \"UsdTransform2d\"");
            w.line(format!(
                "float2 inputs:in.connect = <{here}/Coordinates.outputs:result>"
            ));
            w.line(format!("float2 inputs:scale = {}", tuple(&[u, v])));
            w.line(format!(
                "float2 inputs:translation = {}",
                tuple(&[0.0, 1.0 - v])
            ));
            w.line("float2 outputs:result");
        });
        for (name, map, space, scale, bias) in maps {
            let Some(map) = map else { continue };
            let file = picture_name(self.stage, map);
            self.prim("Shader", name, &[], |w| {
                w.line("uniform token info:id = \"UsdUVTexture\"");
                w.line(format!("asset inputs:file = @{file}@"));
                w.line(format!("token inputs:sourceColorSpace = \"{space}\""));
                w.line(format!(
                    "float2 inputs:st.connect = <{here}/Scale.outputs:result>"
                ));
                w.line("token inputs:wrapS = \"repeat\"");
                w.line("token inputs:wrapT = \"repeat\"");
                w.line(format!("float4 inputs:scale = {}", tuple(&scale)));
                w.line(format!("float4 inputs:bias = {}", tuple(&bias)));
                w.line("float3 outputs:rgb");
                for channel in ["r", "g", "b", "a"] {
                    w.line(format!("float outputs:{channel}"));
                }
            });
        }
    }

    fn sky(&mut self) {
        let Some(sky) = &self.stage.environment else {
            return;
        };
        self.prim("DomeLight", "Sky", &[], |w| {
            w.line(format!("float inputs:intensity = {}", sky.intensity));
            if !sky.rgb.is_empty() {
                w.line("asset inputs:texture:file = @textures/sky.exr@");
                w.line("token inputs:texture:format = \"latlong\"");
            }
            // The middle of the picture is -Z here and +Z in USD.
            let turn = 180.0 + f64::from(sky.turn).to_degrees();
            w.line(format!("float xformOp:rotateY = {}", turn as f32));
            w.line("uniform token[] xformOpOrder = [\"xformOp:rotateY\"]");
        });
    }

    fn camera(&mut self) {
        let Some(camera) = &self.stage.camera else {
            return;
        };
        self.prim("Camera", "Camera", &[], |w| {
            const HEIGHT: f32 = 20.25;
            w.line("float2 clippingRange = (0.05, 10000)");
            w.line(format!(
                "float focalLength = {}",
                HEIGHT / 2.0 / (camera.fov / 2.0).tan()
            ));
            w.line("float horizontalAperture = 36");
            w.line(format!("float verticalAperture = {HEIGHT}"));
            w.line(format!(
                "quatf xformOp:orient = {}",
                quaternion(camera_rotation(camera))
            ));
            w.line(format!(
                "double3 xformOp:translate = {}",
                tuple(&camera.position)
            ));
            w.line("uniform token[] xformOpOrder = [\"xformOp:translate\", \"xformOp:orient\"]");
        });
    }

    /// `inside` tells whether a node above is a moving body.
    fn node(&mut self, i: usize, names: &mut Names, inside: bool) {
        let node = &self.stage.nodes[i];
        let name = names.unique(&node.name);
        let mut facts = vec![format!("displayName = {}", quoted(&node.name))];
        if !node.tags.is_empty() {
            let tags = list(&node.tags, |tag| quoted(tag));
            facts.push(format!("customData = {{ string[] tags = {tags} }}"));
        }
        let body = solid(node).filter(|body| body.dynamic);
        if body.is_some() {
            facts.push(
                "prepend apiSchemas = [\"PhysicsRigidBodyAPI\", \"PhysicsMassAPI\"]".to_owned(),
            );
        }
        let children = self.children[i].clone();
        self.prim("Xform", &name, &facts, |w| {
            if let Some(body) = body {
                w.line(format!("float physics:mass = {}", body.mass));
                w.line(format!(
                    "vector3f physics:velocity = {}",
                    tuple(&body.velocity)
                ));
            }
            let track = w.motion.track(i);
            if inside && body.is_some() {
                // USD does not allow a moving body inside of another one, except with a place of its
                // own in the world.
                w.world_place(i);
            } else {
                w.place(node, track);
            }
            if let Some(mesh) = node.mesh {
                w.mesh(node, &w.stage.meshes[mesh], track);
            } else if let Some(body) = solid(node) {
                w.collider(body);
            }
            if node.light.is_some() {
                w.light(node);
            }
            let mut names = Names::default();
            for taken in ["Mesh", "Light", "Collider"] {
                names.unique(taken);
            }
            for child in children {
                w.node(child, &mut names, inside || body.is_some());
            }
        });
    }

    fn place(&mut self, node: &Node, track: Option<&Track>) {
        let rest = quaternion(unit(node.rotation));
        self.line(format!("quatf xformOp:orient = {rest}"));
        if let Some(track) = track {
            let turns = short_way(&track.rotations);
            let keys = keep_turns(&self.times, &turns);
            self.samples("quatf xformOp:orient", &keys, |key| quaternion(turns[key]));
        }
        self.line(format!("float3 xformOp:scale = {}", tuple(&node.scale)));
        self.line(format!(
            "double3 xformOp:translate = {}",
            tuple(&node.translation)
        ));
        if let Some(track) = track {
            let keys = keep_places(&self.times, &track.translations);
            let place = |key: usize| tuple(&track.translations[key]);
            self.samples("double3 xformOp:translate", &keys, place);
        }
        let order = r#"["xformOp:translate", "xformOp:orient", "xformOp:scale"]"#;
        self.line(format!("uniform token[] xformOpOrder = {order}"));
    }

    fn world_place(&mut self, i: usize) {
        let matrix = |place: Affine| {
            let [x, y, z] = place.columns.map(|c| tuple(&[c[0], c[1], c[2], 0.0]));
            let [a, b, c] = place.shift;
            format!("({x}, {y}, {z}, {})", tuple(&[a, b, c, 1.0]))
        };
        let rest = matrix(self.motion.world(None)[i]);
        self.line(format!("matrix4d xformOp:transform = {rest}"));
        if self.motion.moves(i) {
            let keys: Vec<usize> = (0..self.times.len()).collect();
            let places: Vec<String> = keys
                .iter()
                .map(|&key| matrix(self.motion.world(Some(key))[i]))
                .collect();
            self.samples("matrix4d xformOp:transform", &keys, |key| {
                places[key].clone()
            });
        }
        let order = r#"["!resetXformStack!", "xformOp:transform"]"#;
        self.line(format!("uniform token[] xformOpOrder = {order}"));
    }

    fn mesh(&mut self, node: &Node, mesh: &Mesh, track: Option<&Track>) {
        let body = solid(node);
        let apis = if body.is_some() {
            r#"["MaterialBindingAPI", "PhysicsCollisionAPI", "PhysicsMeshCollisionAPI"]"#
        } else {
            r#"["MaterialBindingAPI"]"#
        };
        let look = self.materials[&node.material].clone();
        self.prim(
            "Mesh",
            "Mesh",
            &[format!("prepend apiSchemas = {apis}")],
            |w| {
                let soft = matches!(
                    node.body,
                    Some(Body {
                        shape: Shape::Soft,
                        ..
                    })
                );
                if soft {
                    w.line("uniform bool doubleSided = 1");
                }
                w.line(format!("float3[] extent = {}", extent(&mesh.positions)));
                let counts = vec!["3"; mesh.triangles.len()].join(", ");
                w.line(format!("int[] faceVertexCounts = [{counts}]"));
                let corners = list(mesh.triangles.as_flattened(), ToString::to_string);
                w.line(format!("int[] faceVertexIndices = {corners}"));
                w.line(format!("rel material:binding = </World/Looks/{look}>"));
                if let Some(body) = body {
                    w.line(format!(
                        "rel material:binding:physics = <{}>",
                        w.surface_path(body)
                    ));
                    w.line(format!(
                        "uniform token physics:approximation = \"{}\"",
                        hull(body)
                    ));
                }

                let bends = track.filter(|track| !track.positions.is_empty());
                let keys = bends.map(|track| keep_shapes(&w.times, &track.positions, usize::MAX));
                let bends = bends.zip(keys);
                if let Some((track, keys)) = &bends {
                    w.samples("float3[] extent", keys, |key| extent(&track.positions[key]));
                }
                if !mesh.normals.is_empty() {
                    let kind = "(\n            interpolation = \"vertex\"\n        )";
                    w.line(format!(
                        "normal3f[] normals = {} {kind}",
                        vectors(&mesh.normals)
                    ));
                    if let Some((track, keys)) = &bends {
                        let smoothing = Smoothing::new(mesh);
                        w.samples("normal3f[] normals", keys, |key| {
                            let shape = &track.positions[key];
                            rounded(&smoothing.normals(shape, &mesh.triangles), 1e3)
                        });
                    }
                }
                w.line(format!("point3f[] points = {}", vectors(&mesh.positions)));
                if let Some((track, keys)) = &bends {
                    let points = |key: usize| rounded(&track.positions[key], 1e5);
                    w.samples("point3f[] points", keys, points);
                }
                if !mesh.uvs.is_empty() {
                    let turned: Vec<[f32; 2]> =
                        mesh.uvs.iter().map(|&[u, v]| [u, 1.0 - v]).collect();
                    let kind = "(\n            interpolation = \"vertex\"\n        )";
                    w.line(format!(
                        "texCoord2f[] primvars:st = {} {kind}",
                        vectors(&turned)
                    ));
                }
                w.line("uniform token subdivisionScheme = \"none\"");
                w.visibility(node, track);
            },
        );
    }

    fn visibility(&mut self, node: &Node, track: Option<&Track>) {
        let word = |visible: bool| {
            if visible {
                "\"inherited\""
            } else {
                "\"invisible\""
            }
        };
        self.line(format!("token visibility = {}", word(node.visible)));
        if let Some(track) = track {
            let keys = keep_changes(&track.visible);
            let value = |key: usize| word(track.visible[key]).to_owned();
            self.samples("token visibility", &keys, value);
        }
    }

    /// A body without a mesh gets an invisible shape.
    fn collider(&mut self, body: &Body) {
        let (kind, size) = match body.shape {
            Shape::Plane => ("Plane", vec!["uniform token axis = \"Y\"".to_owned()]),
            Shape::Box { half } => {
                let size = tuple(&half.map(|x| 2.0 * x));
                let lines = [
                    "double size = 1".to_owned(),
                    format!("float3 xformOp:scale = {size}"),
                    "uniform token[] xformOpOrder = [\"xformOp:scale\"]".to_owned(),
                ];
                ("Cube", lines.to_vec())
            }
            Shape::Sphere { radius } => ("Sphere", vec![format!("double radius = {radius}")]),
            Shape::Capsule {
                radius,
                half_height,
            } => {
                let lines = [
                    "uniform token axis = \"Y\"".to_owned(),
                    format!("double height = {}", 2.0 * half_height),
                    format!("double radius = {radius}"),
                ];
                ("Capsule", lines.to_vec())
            }
            Shape::Hull | Shape::Soft | Shape::Fluid => return,
        };
        let api = r#"prepend apiSchemas = ["MaterialBindingAPI", "PhysicsCollisionAPI"]"#;
        let surface = self.surface_path(body);
        self.prim(kind, "Collider", &[api.to_owned()], |w| {
            w.line(format!("rel material:binding:physics = <{surface}>"));
            w.line("uniform token purpose = \"guide\"");
            for line in size {
                w.line(line);
            }
        });
    }

    fn surface_path(&self, body: &Body) -> String {
        format!("/World/Looks/{}", self.surfaces[&surface(body)])
    }

    fn light(&mut self, node: &Node) {
        let Some(light) = node.light.map(|i| &self.stage.lights[i]) else {
            return;
        };
        let (kind, facts) = match light.kind {
            LightKind::Sun => ("DistantLight", vec![]),
            LightKind::Point => ("SphereLight", vec![]),
            LightKind::Spot { .. } => (
                "SphereLight",
                vec!["prepend apiSchemas = [\"ShapingAPI\"]".to_owned()],
            ),
        };
        self.prim(kind, "Light", &facts, |w| {
            w.line(format!("color3f inputs:color = {}", tuple(&light.color)));
            w.line("bool inputs:normalize = 1");
            if light.kind == LightKind::Sun {
                w.line("float inputs:angle = 0.53");
                w.line(format!("float inputs:intensity = {}", light.intensity));
            } else {
                // A normalized ball of light counts its whole surface, and only a quarter of that
                // faces one side.
                w.line(format!(
                    "float inputs:intensity = {}",
                    4.0 * light.intensity
                ));
                w.line("float inputs:radius = 0.02");
                w.line("bool treatAsPoint = 1");
            }
            if let LightKind::Spot { inner, outer } = light.kind {
                w.line(format!(
                    "float inputs:shaping:cone:angle = {}",
                    outer.to_degrees()
                ));
                let softness = (1.0 - inner / outer.max(1e-6)).clamp(0.0, 1.0);
                w.line(format!("float inputs:shaping:cone:softness = {softness}"));
            }
            if !node.visible {
                w.line("token visibility = \"invisible\"");
            }
        });
    }
}

/// Time codes per second: the rate of the recording if it is regular, and 60 otherwise.
fn rate(times: &[f32]) -> f32 {
    let Some((last, steps)) = times
        .last()
        .zip(times.len().checked_sub(1))
        .filter(|(_, n)| *n > 0)
    else {
        return 60.0;
    };
    let rate = (steps as f32 / last).round();
    let regular = |(i, t): (usize, &f32)| (t * rate - i as f32).abs() < 0.05;
    if rate >= 1.0 && times.iter().enumerate().all(regular) {
        rate
    } else {
        60.0
    }
}

/// Bodies that rigid body physics knows.
fn solid(node: &Node) -> Option<&Body> {
    (node.body.as_ref()).filter(|body| !matches!(body.shape, Shape::Soft | Shape::Fluid))
}

fn surface(body: &Body) -> [u32; 2] {
    [body.friction, body.restitution].map(f32::to_bits)
}

/// How a physics engine should simplify the mesh.
fn hull(body: &Body) -> &'static str {
    match body.shape {
        Shape::Box { .. } => "boundingCube",
        Shape::Sphere { .. } => "boundingSphere",
        Shape::Plane => "none",
        _ => "convexHull",
    }
}

fn rounded(all: &[[f32; 3]], parts: f32) -> String {
    let round = |v: &[f32; 3]| v.map(|x| (x * parts).round() / parts + 0.0);
    vectors(&all.iter().map(round).collect::<Vec<_>>())
}
