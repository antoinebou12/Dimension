//! Finds contradictions in a stage before a writer trips over them.

use crate::ExchangeError;
use crate::stage::{Clip, Mesh, Node, Shape, Stage};

/// Checks indices, lengths and numbers. All writers call it first.
pub fn check(stage: &Stage) -> Result<(), ExchangeError> {
    find(stage).map_err(ExchangeError::Stage)
}

fn find(stage: &Stage) -> Result<(), String> {
    finite("gravity", &stage.gravity)?;
    for (i, node) in stage.nodes.iter().enumerate() {
        check_node(stage, i, node).map_err(|e| format!("node {i} “{}”: {e}", node.name))?;
    }
    for (i, mesh) in stage.meshes.iter().enumerate() {
        check_mesh(mesh).map_err(|e| format!("mesh {i} “{}”: {e}", mesh.name))?;
    }
    for (i, material) in stage.materials.iter().enumerate() {
        let at = |e| format!("material {i} “{}”: {e}", material.name);
        for map in [material.base_map, material.normal_map, material.orm_map] {
            index("texture", map, stage.textures.len()).map_err(at)?;
        }
        finite("the color", &material.base_color).map_err(at)?;
        finite("the glow", &material.emissive).map_err(at)?;
        finite("the texture scale", &material.uv_scale).map_err(at)?;
        let numbers = [material.metallic, material.roughness, material.clearcoat];
        finite("the surface", &numbers).map_err(at)?;
    }
    for (i, texture) in stage.textures.iter().enumerate() {
        let pixels = texture.width as usize * texture.height as usize;
        if pixels == 0 || texture.rgba.len() != 4 * pixels {
            return Err(format!(
                "texture {i} “{}” has {} bytes for {} × {} pixels",
                texture.name,
                texture.rgba.len(),
                texture.width,
                texture.height
            ));
        }
    }
    for light in &stage.lights {
        finite("a light", &light.color)?;
        finite("a light", &[light.intensity, light.range])?;
    }
    if let Some(camera) = &stage.camera {
        finite("the camera", &camera.position)?;
        finite("the camera", &camera.target)?;
        if !(camera.fov > 0.0 && camera.fov < std::f32::consts::PI) {
            return Err(format!("the camera has a view angle of {}", camera.fov));
        }
    }
    if let Some(sky) = &stage.environment {
        // Without any numbers, the picture of the sky is just not part of this stage.
        let pixels = sky.width as usize * sky.height as usize;
        if sky.rgb.len() != 3 * pixels && !sky.rgb.is_empty() {
            return Err(format!(
                "the sky has {} numbers for {} × {} pixels",
                sky.rgb.len(),
                sky.width,
                sky.height
            ));
        }
        finite("the sky", &sky.rgb)?;
        finite("the sky", &[sky.intensity, sky.turn])?;
    }
    match &stage.clip {
        Some(clip) => check_clip(stage, clip),
        None => Ok(()),
    }
}

fn check_node(stage: &Stage, at: usize, node: &Node) -> Result<(), String> {
    if node.parent.is_some_and(|parent| parent >= at) {
        return Err("the parent has to come first".into());
    }
    index("mesh", node.mesh, stage.meshes.len())?;
    index("material", node.material, stage.materials.len())?;
    index("light", node.light, stage.lights.len())?;
    finite("the position", &node.translation)?;
    finite("the scale", &node.scale)?;
    rotation(&node.rotation)?;
    let Some(body) = &node.body else {
        return Ok(());
    };
    finite("the velocity", &body.velocity)?;
    finite("the body", &[body.mass, body.friction, body.restitution])?;
    match body.shape {
        Shape::Box { half } => finite("the box", &half),
        Shape::Sphere { radius } => finite("the ball", &[radius]),
        Shape::Capsule {
            radius,
            half_height,
        } => finite("the capsule", &[radius, half_height]),
        Shape::Plane | Shape::Hull | Shape::Soft | Shape::Fluid => Ok(()),
    }
}

fn check_mesh(mesh: &Mesh) -> Result<(), String> {
    let corners = mesh.positions.len();
    for (what, count) in [
        ("normals", mesh.normals.len()),
        ("texture coordinates", mesh.uvs.len()),
    ] {
        if count != 0 && count != corners {
            return Err(format!("{count} {what} for {corners} corners"));
        }
    }
    let mut used = mesh.triangles.as_flattened().iter();
    if let Some(corner) = used.find(|&&corner| corner as usize >= corners) {
        return Err(format!("a triangle needs corner {corner} of {corners}"));
    }
    finite("a corner", mesh.positions.as_flattened())?;
    finite("a normal", mesh.normals.as_flattened())?;
    finite("a texture coordinate", mesh.uvs.as_flattened())
}

fn check_clip(stage: &Stage, clip: &Clip) -> Result<(), String> {
    finite("a time", &clip.times)?;
    if clip.times.first().is_some_and(|&t| t < 0.0) || !clip.times.is_sorted_by(|a, b| a < b) {
        return Err("the times of the recording do not rise".into());
    }
    let mut seen = vec![false; stage.nodes.len()];
    for track in &clip.tracks {
        let at = |e| format!("the track of node {}: {e}", track.node);
        let node = stage.nodes.get(track.node);
        let node = node.ok_or_else(|| at("the node does not exist".into()))?;
        if std::mem::replace(&mut seen[track.node], true) {
            return Err(at("there are two of them".into()));
        }
        let lengths = [
            track.translations.len(),
            track.rotations.len(),
            track.visible.len(),
            track.positions.len(),
        ];
        let times = clip.times.len();
        if let Some(count) = lengths.iter().find(|&&n| n != 0 && n != times) {
            return Err(at(format!("{count} entries for {times} times")));
        }
        finite("a position", track.translations.as_flattened()).map_err(at)?;
        track.rotations.iter().try_for_each(rotation).map_err(at)?;
        let mesh = node.mesh.map(|mesh| &stage.meshes[mesh]);
        let corners = mesh.map_or(0, |mesh| mesh.positions.len());
        for shape in &track.positions {
            if shape.len() != corners {
                return Err(at(format!("{} corners for {corners}", shape.len())));
            }
            finite("a corner", shape.as_flattened()).map_err(at)?;
        }
    }
    Ok(())
}

fn index(what: &str, index: Option<usize>, count: usize) -> Result<(), String> {
    match index {
        Some(i) if i >= count => Err(format!("{what} {i} does not exist")),
        _ => Ok(()),
    }
}

fn finite(what: &str, numbers: &[f32]) -> Result<(), String> {
    if numbers.iter().all(|x| x.is_finite()) {
        Ok(())
    } else {
        Err(format!("{what} is not a finite number"))
    }
}

fn rotation(q: &[f32; 4]) -> Result<(), String> {
    let length: f32 = q.iter().map(|x| x * x).sum();
    if length.is_finite() && length > 1e-12 {
        Ok(())
    } else {
        Err("a rotation has no length".into())
    }
}
