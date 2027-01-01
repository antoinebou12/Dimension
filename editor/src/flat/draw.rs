//! Pictures of the 2D space: flat colors, borders, a small shine and soft shadows.

use super::document::{Color, Document, Joint, Link, Node, Style, Theme};
use super::ink::{BLACK, Ink, Rgb, Rgba, Tone, WHITE, mix, number_color, shade, with};
use super::paint::{Mesh, Tint};
use super::sim::{Chain, Item, Part, Sim};
use crate::space::Drawing;
use physics::flat::{Kind as Body, SoftBody, Vec2, vec2};
use render::studio::{ToneMap, ViewSettings};
use std::sync::Arc;

const LIGHT: Vec2 = vec2(-0.45, 0.89);
const ACCENT: Rgb = [0.36, 0.86, 1.0];

struct Colors {
    backdrop: [Rgb; 2],
    shadow: f32,
    /// Lines of joints and of the drawing board.
    line: Rgb,
}

fn colors(theme: Theme) -> Colors {
    let hex = |text: &str| Color::parse(text).map_or(WHITE, Color::rgb);
    let (top, bottom, shadow, line) = match theme {
        Theme::Night => ("#1b2033", "#10131f", 0.55, "#c8d2ea"),
        Theme::Dusk => ("#4a3560", "#1d1a33", 0.45, "#f3d9e6"),
        Theme::Paper => ("#fbf9f4", "#ebe6dc", 0.22, "#4b4a57"),
        Theme::Mint => ("#d9f3ec", "#a9dcd6", 0.22, "#2c5a5c"),
        Theme::Blueprint => ("#17539a", "#0d3568", 0.0, "#d8ebff"),
    };
    Colors {
        backdrop: [hex(top), hex(bottom)],
        shadow,
        line: hex(line),
    }
}

pub fn view(doc: &Document) -> ViewSettings {
    ViewSettings {
        tone_map: ToneMap::Linear,
        background: false,
        backdrop: colors(doc.render.theme).backdrop,
        grid: doc.render.grid,
        grid_step: doc.render.grid_step,
        shadows: false,
        occlusion: 0.0,
        bloom: 0.0,
        ..ViewSettings::default()
    }
}

struct Painter<'a> {
    doc: &'a Document,
    sim: &'a Sim,
    ink: Ink<'a>,
    line: Rgb,
}

pub fn draw(doc: &Document, sim: &Sim, selection: &[u32], out: &mut Drawing) {
    let colors = colors(doc.render.theme);
    let mut painter = Painter {
        doc,
        sim,
        ink: Ink {
            fills: &mut out.triangles_on_top,
            lines: &mut out.lines_on_top,
        },
        line: colors.line,
    };
    let live = |item: &Item| doc.node(item.node.id).unwrap_or(&item.node).clone();
    let shown: Vec<(&Item, Arc<Node>)> = sim
        .items()
        .iter()
        .map(|item| (item, live(item)))
        .filter(|(_, node)| doc.is_shown(node))
        .collect();
    let strength = colors.shadow * doc.render.shadow;
    if strength > 0.0 && doc.render.shading != Style::Lines {
        for (item, node) in &shown {
            painter.shadow(item, strength * node.material.opacity);
        }
    }
    for (item, node) in shown
        .iter()
        .filter(|(i, _)| matches!(i.part, Part::Water { .. }))
    {
        painter.water(item, node);
    }
    for (item, node) in &shown {
        match &item.part {
            Part::Body { body, .. } => painter.body(item, node, *body),
            Part::Soft(soft) => painter.soft(node, *soft),
            _ => {}
        }
    }
    for (item, node) in &shown {
        if let Some(joint) = node.joint() {
            painter.joint(item, node, joint);
        }
    }
    let mut selected: Vec<u32> = selection.iter().flat_map(|&id| doc.family(id)).collect();
    selected.sort_unstable();
    selected.dedup();
    for (item, _) in shown
        .iter()
        .filter(|(i, _)| selected.binary_search(&i.node.id).is_ok())
    {
        painter.mark(item);
    }
    painter.debug();
}

/// Blue for slow, over green and yellow, to red for fast.
fn speed_color(speed: f32) -> Rgb {
    const RAMP: [Rgb; 5] = [
        [0.25, 0.38, 0.86],
        [0.16, 0.71, 0.82],
        [0.38, 0.83, 0.42],
        [0.98, 0.80, 0.27],
        [0.97, 0.33, 0.29],
    ];
    let t = (speed / 8.0).clamp(0.0, 1.0) * 4.0;
    let i = (t as usize).min(3);
    mix(RAMP[i], RAMP[i + 1], t - i as f32)
}

impl Painter<'_> {
    fn shadow(&mut self, item: &Item, strength: f32) {
        let offset = vec2(0.05, -0.08);
        match (&item.part, &item.mesh) {
            (Part::Body { body, origin }, Some(mesh)) => {
                let at = self.sim.place(*body, *origin);
                self.ink.shadow(mesh, at, offset, 0.1, strength);
            }
            (Part::Soft(soft), _) => {
                let soft = &self.sim.world.grains.softs[*soft];
                self.soft_shadow(soft, offset, strength);
            }
            _ => {}
        }
    }

    /// Color of a body, or what the view shows in its place.
    fn body_color(&self, node: &Node, body: usize) -> Rgb {
        let own = &self.sim.world.bodies[body];
        let debug = &self.doc.debug;
        let mut color = node.material.color.rgb();
        if self.doc.render.shading == Style::Speed && own.kind != Body::Static {
            color = speed_color(own.velocity.length() + own.spin.abs() * 0.5 * own.geometry.reach);
        }
        if debug.islands {
            color = match self.sim.world.island(body) {
                Some(island) => number_color(island),
                None => [0.36, 0.38, 0.45],
            };
        }
        if debug.sleeping && !own.awake && own.kind == Body::Dynamic {
            color = mix(color, [0.42, 0.43, 0.5], 0.75);
        }
        color
    }

    fn body(&mut self, item: &Item, node: &Node, body: usize) {
        let (Part::Body { origin, .. }, Some(mesh)) = (&item.part, &item.mesh) else {
            return;
        };
        let own = &self.sim.world.bodies[body];
        let at = self.sim.place(body, *origin);
        let color = self.body_color(node, body);
        let bounds = own.bounds();
        let large = own.kind == Body::Static && bounds.max.x - bounds.min.x > 12.0;
        self.shape(mesh, at, color, node, [bounds.min.y, bounds.max.y], large);
        if node.physics.belt != 0.0 {
            self.belt(node, body);
        }
    }

    fn shape(
        &mut self,
        mesh: &Mesh,
        at: physics::flat::Place,
        color: Rgb,
        node: &Node,
        heights: [f32; 2],
        large: bool,
    ) {
        let render = self.doc.render;
        let opacity = node.material.opacity;
        let ink = &mut self.ink;
        let dark = shade(color, -0.42);
        match render.shading {
            Style::Lines => {
                let bright = mix(color, self.line, 0.35);
                ink.fill(&mesh.fill, at, &Tone::plain(with(color, 0.14 * opacity)));
                for ring in &mesh.rings {
                    let colors = [with(bright, opacity); 2];
                    ink.band(ring, at, [-render.border, 0.0], colors);
                }
            }
            Style::Flat => {
                ink.fill(&mesh.fill, at, &Tone::plain(with(color, opacity)));
                for (tint, triangles) in &mesh.marks {
                    ink.fill(
                        triangles,
                        at,
                        &Tone::plain(with(tinted(color, *tint), opacity)),
                    );
                }
            }
            Style::Clean | Style::Speed => {
                let slope = |c: Rgb| {
                    let [low, high] = if large { [-0.1, 0.03] } else { [-0.09, 0.1] };
                    Tone::new(
                        with(shade(c, low), opacity),
                        with(shade(c, high), opacity),
                        heights,
                    )
                };
                ink.fill(&mesh.fill, at, &slope(color));
                for (tint, triangles) in &mesh.marks {
                    ink.fill(triangles, at, &slope(tinted(color, *tint)));
                }
                for ring in &mesh.rings {
                    let border = if node.material.border {
                        render.border
                    } else {
                        0.0
                    };
                    if render.shine > 0.0 {
                        let strength = 0.42 * render.shine * opacity;
                        let width = 0.6 * render.border.max(0.02);
                        ink.shine(ring, at, [border, border + width], LIGHT, WHITE, strength);
                    }
                    if border > 0.0 {
                        ink.band(ring, at, [-border, 0.0], [with(dark, opacity); 2]);
                    }
                }
            }
        }
    }

    /// Arrows that run along the top of a conveyor belt.
    fn belt(&mut self, node: &Node, body: usize) {
        let own = &self.sim.world.bodies[body];
        let color = with(shade(node.material.color.rgb(), 0.55), 0.9);
        let run = self.sim.world.time as f32 * node.physics.belt;
        for part in &own.geometry.parts {
            let n = part.points.len();
            for i in 0..n {
                let place = own.center();
                let [a, b] = [part.points[i], part.points[(i + 1) % n]].map(|p| place.apply(p));
                let way = b - a;
                let (length, along) = (way.length(), way.unit());
                if along.right().y < 0.7 || length < 0.5 {
                    continue;
                }
                let forth = if node.physics.belt < 0.0 { -1.0 } else { 1.0 };
                let mut t = (-run).rem_euclid(0.5);
                while t < length - 0.1 {
                    let tip = a + along * t - along.right() * 0.12;
                    for side in [-1.0, 1.0] {
                        let back = tip + along * (0.1 * forth) + along.right() * (0.07 * side);
                        self.ink.segment(back, tip, 0.035, color);
                    }
                    t += 0.5;
                }
            }
        }
    }

    fn water(&mut self, item: &Item, node: &Node) {
        let Part::Water { first, count } = item.part else {
            return;
        };
        let grains = &self.sim.world.grains;
        let spacing = self.sim.world.settings.water.spacing;
        let color = node.material.color.rgb();
        let all = first..first + count;
        if self.doc.render.drops {
            for i in all {
                let p = grains.position[i];
                let light = (grains.velocity[i].length() / 9.0).min(0.55);
                self.ink
                    .polygon(p, 0.5 * spacing, 10, with(shade(color, light), 0.95));
                let spot = p + vec2(-0.14, 0.16) * spacing;
                self.ink.polygon(spot, 0.13 * spacing, 6, with(WHITE, 0.55));
            }
            return;
        }
        // Large discs run together, and the smaller ones leave a rim.
        let rim = with(shade(color, 0.45), 1.0);
        for i in all.clone() {
            self.ink
                .polygon(grains.position[i], 0.98 * spacing, 10, rim);
        }
        let area = self
            .sim
            .bounds(item)
            .unwrap_or(physics::flat::Bounds::EMPTY);
        let tone = Tone::new(
            with(shade(color, -0.22), 1.0),
            with(color, 1.0),
            [area.min.y, area.min.y + 2.5],
        );
        for i in all {
            let p = grains.position[i];
            let foam = (grains.velocity[i].length() / 14.0).min(0.5);
            let [r, g, b, _] = tone.at(p.y);
            self.ink
                .polygon(p, 0.74 * spacing, 9, with(shade([r, g, b], foam), 1.0));
        }
    }

    /// The border of a soft body as closed lines, and its strips as open ones.
    fn hems(&self, soft: &SoftBody) -> Vec<(Vec<Vec2>, bool)> {
        let mut edges = soft.border();
        let closed = !edges.is_empty();
        if !closed {
            edges = soft
                .links
                .iter()
                .map(|l| l.map(|i| soft.nodes[i]))
                .collect();
        }
        let mut hems = Vec::new();
        while !edges.is_empty() {
            let start = edges
                .iter()
                .position(|e| edges.iter().all(|o| o[1] != e[0]))
                .unwrap_or(0);
            let [first, mut end] = edges.swap_remove(start);
            let mut line = vec![first, end];
            while let Some(next) = edges.iter().position(|e| e[0] == end) {
                end = edges.swap_remove(next)[1];
                line.push(end);
            }
            if closed && end == first {
                line.pop();
            }
            let points = line
                .iter()
                .map(|&g| self.sim.world.grains.position[g])
                .collect();
            hems.push((points, closed && end == first));
        }
        hems
    }

    fn soft_shadow(&mut self, soft: &SoftBody, by: Vec2, strength: f32) {
        const EDGE: f32 = 0.1;
        let (dark, clear) = (with(BLACK, strength), with(BLACK, 0.0));
        for t in &soft.triangles {
            let corners = t.map(|i| self.sim.world.grains.position[soft.nodes[i]] + by);
            self.ink.triangle(corners, [dark; 3]);
        }
        let r = soft.radius;
        for (points, closed) in self.hems(soft) {
            let n = points.len();
            let way = |i: usize, j: usize| (points[j % n] - points[i % n]).unit().right();
            let out = |i: usize| {
                if closed {
                    (way(i + n - 1, i) + way(i, i + 1)).unit()
                } else {
                    (way(i.max(1) - 1, i.max(1)) + way(i.min(n - 2), i.min(n - 2) + 1)).unit()
                }
            };
            let bands: &[_] = if closed {
                &[([0.0, r], [dark, dark]), ([r, r + EDGE], [dark, clear])]
            } else {
                &[
                    ([-r, r], [dark, dark]),
                    ([r, r + EDGE], [dark, clear]),
                    ([-r, -r - EDGE], [dark, clear]),
                ]
            };
            for i in 0..if closed { n } else { n - 1 } {
                let j = (i + 1) % n;
                let at = |k: usize, far: f32| points[k] + by + out(k) * far;
                for ([near, far], colors) in bands {
                    self.ink.quad(
                        [at(i, *near), at(j, *near), at(j, *far), at(i, *far)],
                        *colors,
                    );
                }
            }
        }
    }

    /// A soft body, with everything up to `radius` around its nodes.
    fn skin(&mut self, soft: &SoftBody, radius: f32, by: Vec2, color: Rgba) {
        let x = |g: usize| self.sim.world.grains.position[g] + by;
        for t in &soft.triangles {
            self.ink.triangle(t.map(|i| x(soft.nodes[i])), [color; 3]);
        }
        let links = soft.links.iter().map(|l| l.map(|i| soft.nodes[i]));
        for [a, b] in soft.border().into_iter().chain(links) {
            self.ink.segment(x(a), x(b), 2.0 * radius, color);
            self.ink.polygon(x(a), radius, 12, color);
            self.ink.polygon(x(b), radius, 12, color);
        }
    }

    fn soft(&mut self, node: &Node, soft: usize) {
        let sim = self.sim;
        let soft = &sim.world.grains.softs[soft];
        let render = self.doc.render;
        let speed = |g: usize| sim.world.grains.velocity[g].length();
        let color = if render.shading == Style::Speed {
            let sum: f32 = soft.nodes.iter().map(|&g| speed(g)).sum();
            speed_color(sum / soft.nodes.len() as f32)
        } else {
            node.material.color.rgb()
        };
        let opacity = node.material.opacity;
        let border = if node.material.border && render.shading != Style::Flat {
            render.border.min(0.45 * soft.radius)
        } else {
            0.0
        };
        if render.shading == Style::Lines {
            let bright = with(mix(color, self.line, 0.35), opacity);
            for [a, b] in soft.border() {
                let [a, b] = [a, b].map(|g| sim.world.grains.position[g]);
                let out = (b - a).unit().right() * soft.radius;
                self.ink.segment(a + out, b + out, render.border, bright);
            }
            for l in &soft.links {
                let [a, b] = l.map(|i| sim.world.grains.position[soft.nodes[i]]);
                self.ink.segment(a, b, render.border, bright);
            }
        } else {
            if border > 0.0 {
                self.skin(
                    soft,
                    soft.radius,
                    Vec2::ZERO,
                    with(shade(color, -0.42), opacity),
                );
            }
            self.skin(soft, soft.radius - border, Vec2::ZERO, with(color, opacity));
            if render.shine > 0.0 && render.shading != Style::Flat {
                for [a, b] in soft.border() {
                    let [a, b] = [a, b].map(|g| sim.world.grains.position[g]);
                    let out = (b - a).unit().right();
                    let lit = out.dot(LIGHT);
                    if lit > 0.15 {
                        let by = out * (soft.radius - border - 0.4 * render.border);
                        let light = with(WHITE, 0.38 * render.shine * lit * opacity);
                        self.ink.segment(a + by, b + by, 0.6 * render.border, light);
                    }
                }
            }
        }
        for &g in &soft.nodes {
            if sim.world.grains.mass(g).is_none() {
                self.pin(sim.world.grains.position[g], 0.05);
            }
        }
    }

    fn pin(&mut self, at: Vec2, radius: f32) {
        self.ink.disc(at, radius * 1.35, with(BLACK, 0.75));
        self.ink.disc(at, radius, with(self.line, 1.0));
        self.ink.disc(at, radius * 0.4, with(BLACK, 0.8));
    }

    fn joint(&mut self, item: &Item, node: &Node, joint: &Joint) {
        let color = node.material.color.rgb();
        let dark = with(shade(color, -0.45), 1.0);
        if let Part::Chain(chain) = &item.part {
            self.chain(chain, joint, node);
            return;
        }
        let Part::Joint(number) = item.part else {
            return;
        };
        let Some([a, b]) = self.sim.anchors(number) else {
            return;
        };
        let way = b - a;
        match joint.link {
            Link::Spring => {
                let (along, side) = (way.unit(), way.unit().left());
                let length = way.length();
                let turns = 9;
                let foot = (0.12 * length).min(0.18);
                let mut coil = vec![a, a + along * foot];
                for k in 0..2 * turns {
                    let t = foot + (length - 2.0 * foot) * (k as f32 + 0.5) / (2 * turns) as f32;
                    let out = if k % 2 == 0 { 0.11 } else { -0.11 };
                    coil.push(a + along * t + side * out);
                }
                coil.extend([b - along * foot, b]);
                self.ink.thick(&coil, 0.065, dark);
                self.ink.thick(&coil, 0.036, with(shade(color, 0.12), 1.0));
            }
            Link::Rod => {
                self.ink.thick(&[a, b], 0.13, dark);
                self.ink.thick(&[a, b], 0.075, with(color, 1.0));
            }
            Link::Cord => {
                let line = super::shape::sag(a, b, joint.length.max(way.length()), 12);
                self.ink.thick(&line, 0.06, dark);
                self.ink.thick(&line, 0.032, with(shade(color, 0.15), 1.0));
            }
            Link::Weld => {
                for (size, color) in [(0.12, dark), (0.08, with(shade(color, 0.2), 1.0))] {
                    self.ink.polygon(b, size, 4, color);
                }
                return;
            }
            _ => {
                self.ink.disc(b, 0.12, dark);
                self.ink.disc(b, 0.09, with(color, 1.0));
                self.ink.disc(b, 0.04, with(WHITE, 0.95));
                if joint.motor {
                    self.motor(b, joint.speed, number, color);
                }
                return;
            }
        }
        self.pin(a, 0.055);
        self.pin(b, 0.055);
    }

    /// A ring with two arrows that turn with the motor.
    fn motor(&mut self, at: Vec2, speed: f32, number: Option<usize>, color: Rgb) {
        let turn = number.map_or(0.0, |j| {
            let bodies = &self.sim.world.bodies;
            bodies[self.sim.world.joints[j].b].angle
        });
        let forth = if speed < 0.0 { -1.0 } else { 1.0 };
        let color = with(shade(color, 0.3), 1.0);
        for start in [0.0, std::f32::consts::PI] {
            let on = |t: f32| {
                let (sin, cos) = physics::flat::sin_cos(turn + start + forth * t);
                at + vec2(cos, sin) * 0.18
            };
            let arc: Vec<Vec2> = (0..=6).map(|k| on(0.3 * k as f32)).collect();
            self.ink.thick(&arc, 0.03, color);
            self.ink
                .arrow(on(1.7), (on(2.2) - on(1.7)) * 1.2, 0.03, color);
        }
    }

    fn chain(&mut self, chain: &Chain, joint: &Joint, node: &Node) {
        let sim = self.sim;
        let color = node.material.color.rgb();
        let (dark, bright) = (with(shade(color, -0.45), 1.0), with(color, 1.0));
        let wide = joint.thickness;
        let lines = sim.lines(chain);
        match joint.link {
            Link::Bridge => {
                for &body in &chain.bodies {
                    let own = &sim.world.bodies[body];
                    let at = own.frame();
                    let half = chain.half * 0.94;
                    let (a, b) = (vec2(-half, 0.0), vec2(half, 0.0));
                    let inside = vec2(self.doc.render.border, 0.0);
                    let color = self.body_color(node, body);
                    let edge = with(shade(color, -0.42), 1.0);
                    self.ink.segment(at.apply(a), at.apply(b), wide, edge);
                    let [a, b] = [a + inside, b - inside].map(|p| at.apply(p));
                    let own = with(color, 1.0);
                    self.ink
                        .segment(a, b, wide - 2.0 * self.doc.render.border, own);
                    let up = (b - a).unit().left() * (0.22 * wide);
                    self.ink
                        .segment(a + up, b + up, 0.12 * wide, with(WHITE, 0.3));
                }
                for line in &lines {
                    for &p in line {
                        self.ink.disc(p, 0.2 * wide, with(self.line, 0.9));
                    }
                }
            }
            Link::Chain => {
                for (k, &body) in chain.bodies.iter().enumerate() {
                    let at = sim.world.bodies[body].frame();
                    let half = chain.half;
                    let [a, b] = [-half, half].map(|x| at.apply(vec2(x, 0.0)));
                    if k % 2 == 0 {
                        self.ink.thick(&[a, b], wide * 1.25, dark);
                        self.ink.thick(&[a, b], wide * 0.95, bright);
                        self.ink
                            .thick(&[a.lerp(b, 0.12), a.lerp(b, 0.88)], wide * 0.4, dark);
                    } else {
                        self.ink.thick(&[a, b], wide * 0.62, dark);
                        self.ink
                            .thick(&[a, b], wide * 0.36, with(shade(color, 0.25), 1.0));
                    }
                }
            }
            _ => {
                let smooth: Vec<Vec<Vec2>> = lines.iter().map(|l| curve(l)).collect();
                for line in &smooth {
                    self.ink.thick(line, wide, dark);
                }
                for line in &smooth {
                    self.ink.thick(line, wide * 0.62, bright);
                    for p in line.iter().skip(1).step_by(2) {
                        self.ink.disc(*p, wide * 0.13, with(shade(color, 0.4), 0.9));
                    }
                }
            }
        }
        let ends = [chain.joints.first(), chain.joints.last()].map(|j| j.copied().flatten());
        for joint in ends.into_iter().flatten() {
            if let Some([_, at]) = sim.anchors(Some(joint)) {
                self.pin(at, 0.055);
            }
        }
    }

    /// A line around a selected object.
    fn mark(&mut self, item: &Item) {
        let color = with(ACCENT, 0.95);
        let glow = with(ACCENT, 0.25);
        match (&item.part, &item.mesh) {
            (Part::Body { body, origin }, Some(mesh)) => {
                let at = self.sim.place(*body, *origin);
                for ring in &mesh.rings {
                    self.ink.band(ring, at, [0.015, 0.055], [color; 2]);
                    self.ink
                        .band(ring, at, [0.055, 0.14], [glow, with(ACCENT, 0.0)]);
                }
            }
            (Part::Soft(soft), _) => {
                let sim = self.sim;
                let soft = &sim.world.grains.softs[*soft];
                let edges = soft.border();
                let links = soft.links.iter().map(|l| l.map(|i| soft.nodes[i]));
                let both = |[a, b]: [usize; 2]| [[a, b], [b, a]];
                let edges = edges.into_iter().chain(links.flat_map(both));
                for [a, b] in edges {
                    let [a, b] = [a, b].map(|g| sim.world.grains.position[g]);
                    let out = (b - a).unit().right() * (soft.radius + 0.035);
                    self.ink.thick(&[a + out, b + out], 0.04, color);
                }
            }
            (Part::Joint(joint), _) => match self.sim.anchors(*joint) {
                Some([a, b]) if (b - a).length() > 0.05 => {
                    self.ink.thick(&[a, b], 0.3, with(ACCENT, 0.28));
                }
                Some([_, b]) => self.ink.circle(b, 0.27, 0.045, color),
                None => {}
            },
            (Part::Chain(chain), _) => {
                for line in self.sim.lines(chain) {
                    self.ink.thick(&line, 0.32, with(ACCENT, 0.28));
                }
            }
            (Part::Water { .. }, _) => {
                if let Some(b) = self.sim.bounds(item) {
                    let corners = [
                        b.min,
                        vec2(b.max.x, b.min.y),
                        b.max,
                        vec2(b.min.x, b.max.y),
                        b.min,
                    ];
                    self.ink.thick(&corners, 0.04, color);
                }
            }
            _ => {}
        }
    }

    fn debug(&mut self) {
        let debug = self.doc.debug;
        let world = &self.sim.world;
        let present = || world.bodies.iter().enumerate().filter(|(_, b)| b.present);
        if debug.parts {
            for (_, body) in present() {
                let at = body.center();
                for part in body.geometry.parts.iter().filter(|p| p.points.len() > 2) {
                    let points: Vec<Vec2> = part.points.iter().map(|&p| at.apply(p)).collect();
                    self.ink.closed(&points, with(WHITE, 0.55));
                }
            }
        }
        if debug.boxes {
            for (_, body) in present() {
                let b = body.bounds();
                let corners = [b.min, vec2(b.max.x, b.min.y), b.max, vec2(b.min.x, b.max.y)];
                self.ink.closed(&corners, with([0.55, 1.0, 0.65], 0.75));
            }
        }
        if debug.joints {
            for joint in 0..world.joints.len() {
                let Some([a, b]) = self.sim.anchors(Some(joint)) else {
                    continue;
                };
                let own = &world.joints[joint];
                if let Some(first) = own.a {
                    self.ink
                        .line(world.bodies[first].position, a, with([1.0, 0.75, 0.3], 0.9));
                }
                self.ink.line(a, b, with([1.0, 0.75, 0.3], 0.9));
                self.ink
                    .line(b, world.bodies[own.b].position, with([1.0, 0.75, 0.3], 0.9));
                self.ink.circle(b, 0.07, 0.02, with([1.0, 0.75, 0.3], 1.0));
            }
        }
        if debug.centers {
            for (_, body) in present().filter(|(_, b)| b.kind != Body::Static) {
                let at = body.center();
                self.ink.disc(at.position, 0.055, with(WHITE, 1.0));
                self.ink.disc(at.position, 0.035, with(BLACK, 1.0));
                for (way, color) in [
                    (vec2(0.28, 0.0), [1.0, 0.36, 0.38]),
                    (vec2(0.0, 0.28), [0.4, 0.92, 0.5]),
                ] {
                    let way = at.rotation.apply(way);
                    self.ink
                        .arrow(at.position + way * 0.2, way * 0.8, 0.022, with(color, 1.0));
                }
            }
        }
        if debug.velocities {
            for (_, body) in present().filter(|(_, b)| b.velocity.length() > 0.02) {
                let way = body.velocity * (0.15 * debug.arrows);
                self.ink
                    .arrow(body.position, way, 0.035, with([0.45, 0.95, 0.6], 0.95));
            }
        }
        if debug.contacts || debug.impulses {
            self.contacts(debug.contacts, debug.impulses, debug.arrows);
        }
    }

    fn contacts(&mut self, points: bool, impulses: bool, factor: f32) {
        let world = &self.sim.world;
        let per_newton = {
            let weights = world
                .bodies
                .iter()
                .filter(|b| b.present && b.kind == Body::Dynamic);
            let heaviest = weights.map(|b| b.mass()).fold(0.0, f32::max);
            let g = world.settings.gravity.length().max(1.0);
            let h = 1.0 / (self.doc.world.rate * self.doc.world.substeps as f32);
            0.5 * factor / (heaviest * g * h).max(1e-9)
        };
        for contact in world.contacts() {
            for (i, p) in contact.points().iter().enumerate() {
                let at = world.contact_at(contact, i);
                if impulses && p.normal_impulse > 0.0 {
                    let push = contact.normal * (p.normal_impulse * per_newton);
                    let rub = contact.normal.left() * (p.tangent_impulse * per_newton);
                    self.ink
                        .arrow(at, push, 0.03, with([1.0, 0.45, 0.35], 0.95));
                    self.ink
                        .arrow(at, rub, 0.025, with([1.0, 0.85, 0.35], 0.95));
                }
                if points {
                    let touching = p.separation < 0.005 || p.normal_impulse > 0.0;
                    let color = if touching {
                        [1.0, 0.33, 0.42]
                    } else {
                        [0.55, 0.65, 0.85]
                    };
                    self.ink.disc(at, 0.05, with(BLACK, 0.8));
                    self.ink.disc(at, 0.035, with(color, 1.0));
                }
            }
        }
    }
}

fn tinted(color: Rgb, tint: Tint) -> Rgb {
    match tint {
        Tint::Shade(by) => shade(color, by),
        Tint::Own(rgb) => Color(rgb).rgb(),
    }
}

/// Two points in place of each corner make a rope look bent and not broken.
fn curve(points: &[Vec2]) -> Vec<Vec2> {
    let mut line = points.to_vec();
    for _ in 0..2 {
        if line.len() < 3 {
            break;
        }
        let mut next = vec![line[0]];
        for w in line.windows(2) {
            next.extend([w[0].lerp(w[1], 0.25), w[0].lerp(w[1], 0.75)]);
        }
        next.push(line[line.len() - 1]);
        line = next;
    }
    line
}

impl super::Flat {
    pub(super) fn profile_hit(
        &self,
        xy: [f32; 2],
        target: Option<u32>,
        radius: f32,
    ) -> Option<crate::space::Hit> {
        use super::document::{Kind, Motion};
        self.document
            .nodes
            .iter()
            .filter_map(|node| {
                if target.is_some_and(|id| id != node.id)
                    || !matches!(node.kind, Kind::Hills { .. })
                    || node.locked
                    || node.physics.motion != Motion::Static
                    || !self.document.is_shown(node)
                {
                    return None;
                }
                let t = &node.transform;
                if t.scale.iter().any(|s| !s.is_finite() || *s < 0.001) {
                    return None;
                }
                let local = t.undo(xy.into());
                let samples = super::profile::samples(node).ok()?;
                let x = local.x.clamp(samples.first()?[0], samples.last()?[0]);
                let i = samples
                    .partition_point(|p| p[0] < x)
                    .clamp(1, samples.len() - 1);
                let [a, b] = samples[i - 1];
                let [c, d] = samples[i];
                let y = b + (d - b) * ((x - a) / (c - a));
                let p = t.apply(vec2(x, y));
                let distance = (p.x - xy[0]).hypot(p.y - xy[1]);
                if target.is_none() && distance > radius {
                    return None;
                }
                let (sin, cos) = physics::flat::sin_cos(t.rotation.to_radians());
                Some(crate::space::Hit {
                    id: node.id,
                    point: [p.x, p.y, 0.0],
                    distance,
                    normal: [-sin, cos, 0.0],
                })
            })
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
    }
}
