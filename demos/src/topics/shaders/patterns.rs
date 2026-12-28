//! Patterns that come from folding the plane, and noise that is bent by noise.

use wasm_bindgen::prelude::*;

/// One line of a pattern, and what it does.
type Line = (&'static str, &'static str);

/// Each pattern is a list of lines that change `p`, the place that is looked up in the stamp. The
/// letter `K` stands for the number of the slider.
const PATTERNS: [(&str, &[Line]); 8] = [
    (
        "tiles",
        &[
            (
                "p = K * p;",
                "Make the numbers larger. The stamp still has the size 1, so it looks smaller.",
            ),
            (
                "p = fract(p) - 0.5;",
                "Keep only the part after the point. It starts again after each 1, and so does the stamp. The 0.5 puts the middle of a tile at zero.",
            ),
        ],
    ),
    (
        "bricks",
        &[
            ("p = K * p;", "Make the numbers larger."),
            (
                "p.x += 0.5 * mod(floor(p.y), 2.0);",
                "Move every other row by half a tile. The rest after dividing the row by 2 is 0 or 1.",
            ),
            (
                "p = fract(p) - 0.5;",
                "Cut into tiles, as before. The cuts now follow the moved rows.",
            ),
        ],
    ),
    (
        "mirrors",
        &[
            ("p = K * p;", "Make the numbers larger."),
            (
                "p = mod(p, 2.0) - 1.0;",
                "Start again after each 2 instead of each 1.",
            ),
            (
                "p = abs(p) - 0.5;",
                "Fold along both axes. The left half becomes a mirror image of the right half, so the edges of the tiles always fit together.",
            ),
        ],
    ),
    (
        "turned",
        &[
            ("p = K * p;", "Make the numbers larger."),
            (
                "vec2 cell = floor(p);",
                "Remember the number of the tile, because the next line throws it away. The picture stays the same.",
            ),
            ("p = fract(p) - 0.5;", "Cut into tiles."),
            (
                "p = turn(1.5708 * floor(4.0 * chance(cell))) * p;",
                "Turn each tile by 0, 1, 2 or 3 quarters. The number of the tile picks one by chance, and always the same one.",
            ),
        ],
    ),
    (
        "ring",
        &[
            (
                "float slice = 6.2832 / floor(K + 2.0);",
                "Cut the circle into slices. This is the angle of one slice, and the picture stays the same.",
            ),
            (
                "p = vec2(atan(p.y, p.x), length(p));",
                "Use the angle and the distance instead of x and y. A circle becomes a straight line.",
            ),
            (
                "p.x = mod(p.x + 0.5 * slice, slice) - 0.5 * slice;",
                "Start again after each slice, as in the tiles.",
            ),
            (
                "p = p.y * vec2(sin(p.x), cos(p.x));",
                "Go back to x and y. Now all slices see the same slice.",
            ),
            (
                "p = 2.6 * p - vec2(0.0, 1.6);",
                "Move the stamp away from the middle and make it smaller.",
            ),
        ],
    ),
    (
        "kaleidoscope",
        &[
            (
                "float slice = 6.2832 / floor(K + 1.0);",
                "The angle of one slice. The picture stays the same.",
            ),
            (
                "float angle = mod(atan(p.y, p.x), slice);",
                "The angle inside of the slice.",
            ),
            (
                "angle = abs(angle - 0.5 * slice);",
                "Fold the slice in the middle, like two mirrors that meet at the center.",
            ),
            (
                "p = length(p) * vec2(cos(angle), sin(angle));",
                "Go back to x and y with the folded angle.",
            ),
            (
                "p = fract(3.0 * p - 0.1 * u_time) - 0.5;",
                "Cut into tiles that move slowly. The mirrors stay where they are.",
            ),
        ],
    ),
    (
        "twist",
        &[
            (
                "p = turn(0.6 * K * length(p)) * p;",
                "Turn each place, and turn it more the farther it is from the middle.",
            ),
            ("p = 3.0 * p;", "Make the numbers larger."),
            (
                "p = fract(p) - 0.5;",
                "Cut into tiles. They are square for the numbers, and bent on the screen.",
            ),
        ],
    ),
    (
        "waves",
        &[
            ("p = 3.0 * p;", "Make the numbers larger."),
            (
                "p += 0.07 * K * sin(3.0 * p.yx + u_time);",
                "Push x by a wave along y, and y by a wave along x.",
            ),
            (
                "p = fract(p) - 0.5;",
                "Cut into tiles. The cuts follow the waves.",
            ),
        ],
    ),
];

/// Stamps that a pattern can repeat. Each one is a function from a place to a color.
const STAMPS: [(&str, &str); 3] = [
    (
        "letter",
        // The letter F has no symmetry, so every turn and every mirror shows.
        "  float ink = max(max(block(p + vec2(0.16, 0.0), vec2(0.07, 0.32)),\n\
         \x20   block(p - vec2(0.02, 0.25), vec2(0.2, 0.07))), block(p - vec2(-0.02, 0.02), vec2(0.15, 0.06)));\n\
         \x20 vec3 paper = mix(vec3(0.98, 0.9, 0.76), vec3(0.7, 0.85, 0.95), p.x + 0.5);\n\
         \x20 color = mix(paper, vec3(0.75, 0.2, 0.15), ink);",
    ),
    (
        "arcs",
        // Two quarter circles, after the tiles of Truchet and Smith. They fit in all four turns.
        "  float a = abs(length(p + 0.5) - 0.5);\n\
         \x20 float b = abs(length(p - 0.5) - 0.5);\n\
         \x20 float ink = 1.0 - smoothstep(0.09, 0.12, min(a, b));\n\
         \x20 color = mix(vec3(0.1, 0.2, 0.32), vec3(0.98, 0.78, 0.35), ink);",
    ),
    (
        "eye",
        "  float far = length(p);\n\
         \x20 color = mix(vec3(0.98, 0.95, 0.88), vec3(0.15, 0.55, 0.55), 1.0 - smoothstep(0.38, 0.4, far));\n\
         \x20 color = mix(color, vec3(0.95, 0.5, 0.25), 1.0 - smoothstep(0.2, 0.22, length(p - vec2(0.1, 0.06))));",
    ),
];

/// What comes before the lines of the pattern.
const TOOLS: &str = "uniform vec2 u_resolution;\n\
uniform float u_time;\n\
mat2 turn(float angle) { return mat2(cos(angle), sin(angle), -sin(angle), cos(angle)); }\n\
float chance(vec2 cell) { return fract(sin(dot(cell, vec2(12.7, 78.2))) * 4375.5); }\n\
float block(vec2 p, vec2 size) { return step(abs(p.x), size.x) * step(abs(p.y), size.y); }\n";

fn lines(name: &str) -> Option<&'static [Line]> {
    let found = PATTERNS.iter().find(|(known, _)| *known == name);
    found.map(|(_, lines)| *lines)
}

/// The lines of a pattern. Every line is followed by a sentence about it.
#[wasm_bindgen(js_name = patternLines)]
#[must_use]
pub fn pattern_lines(name: &str, amount: f32) -> Option<Vec<String>> {
    let number = format!("{:.1}", amount.clamp(1.0, 8.0));
    let pair = |(line, words): &Line| [line.replace('K', &number), (*words).to_owned()];
    lines(name).map(|lines| lines.iter().flat_map(pair).collect())
}

/// A shader that stops after some lines of a pattern and shows the stamp there. Its last line but
/// two holds `vec4(p, …)`, so a page can ask for the place that a pixel looks up.
#[wasm_bindgen(js_name = patternShader)]
#[must_use]
pub fn pattern_shader(name: &str, stamp: &str, amount: f32, steps: usize) -> Option<String> {
    let number = format!("{:.1}", amount.clamp(1.0, 8.0));
    let folds: String = lines(name)?
        .iter()
        .take(steps)
        .map(|(line, _)| format!("  {}\n", line.replace('K', &number)))
        .collect();
    let (_, stamp) = STAMPS.iter().find(|(known, _)| *known == stamp)?;
    Some(format!(
        "{TOOLS}vec3 stamp(vec2 p) {{\n  vec3 color;\n{stamp}\n\
         \x20 float edge = max(abs(p.x), abs(p.y));\n\
         \x20 color = mix(color, vec3(0.93, 0.93, 0.91), step(0.5, edge));\n\
         \x20 return color;\n}}\nvoid main() {{\n\
         \x20 vec2 p = (gl_FragCoord.xy - 0.5 * u_resolution) / u_resolution.y;\n{folds}\
         \x20 vec2 place = p;\n\
         \x20 gl_FragColor = vec4(stamp(p), 1.0);\n}}\n"
    ))
}

/// Clouds whose places are pushed by other clouds, `rounds` times. After Quilez, "Domain warping".
#[wasm_bindgen(js_name = warpShader)]
#[must_use]
pub fn warp_shader(rounds: usize, strength: f32) -> String {
    let strength = strength.clamp(0.0, 8.0);
    let push = match rounds {
        0 => "  vec2 q = vec2(0.0);\n",
        1 => "  vec2 q = two(p);\n",
        _ => "  vec2 q = two(p + strength * two(p));\n",
    };
    format!(
        "uniform vec2 u_resolution;\n\
         uniform float u_time;\n\
         float chance(vec2 cell) {{ return fract(sin(dot(cell, vec2(12.7, 78.2))) * 4375.5); }}\n\
         float noise(vec2 st) {{\n\
         \x20 vec2 cell = floor(st);\n\
         \x20 vec2 t = fract(st);\n\
         \x20 t = t * t * (3.0 - 2.0 * t);\n\
         \x20 float low = mix(chance(cell), chance(cell + vec2(1.0, 0.0)), t.x);\n\
         \x20 float high = mix(chance(cell + vec2(0.0, 1.0)), chance(cell + vec2(1.0, 1.0)), t.x);\n\
         \x20 return mix(low, high, t.y);\n}}\n\
         float clouds(vec2 st) {{\n\
         \x20 float sum = 0.0;\n\
         \x20 float size = 0.5;\n\
         \x20 for (int i = 0; i < 4; i++) {{\n\
         \x20   sum += size * noise(st);\n\
         \x20   st = 2.0 * st + 7.3;\n\
         \x20   size *= 0.5;\n\
         \x20 }}\n\
         \x20 return sum;\n}}\n\
         vec2 two(vec2 st) {{ return vec2(clouds(st), clouds(st + vec2(5.2, 1.3))) - 0.47; }}\n\
         void main() {{\n\
         \x20 vec2 p = 3.0 * gl_FragCoord.xy / u_resolution.y + 0.1 * u_time;\n\
         \x20 float strength = {strength:?};\n{push}\
         \x20 float shade = clouds(p + strength * q);\n\
         \x20 vec3 color = mix(vec3(0.08, 0.12, 0.25), vec3(0.98, 0.9, 0.75), smoothstep(0.2, 0.75, shade));\n\
         \x20 color = mix(color, vec3(0.8, 0.3, 0.2), clamp(2.0 * abs(q.x), 0.0, 0.8));\n\
         \x20 gl_FragColor = vec4(color, 1.0);\n}}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::super::PixelShader;
    use super::*;

    /// The colors of a picture, and the places that its pixels look up.
    fn picture(text: &str) -> (Vec<u8>, Vec<f32>) {
        let (width, height) = (60, 40);
        let mut shader =
            PixelShader::new(text, width, height).unwrap_or_else(|e| panic!("{e}\n{text}"));
        shader.set(0.7, 0.0, 0.0);
        let colors = shader.paint().unwrap();
        let line = text.lines().position(|l| l.contains("vec2 place = p;"));
        (
            colors,
            line.map_or(Vec::new(), |l| shader.layer(l + 1).unwrap()),
        )
    }

    #[test]
    fn every_pattern_works_after_every_line() {
        for (name, lines) in PATTERNS {
            for (stamp, _) in STAMPS {
                for steps in 0..=lines.len() {
                    for amount in [1.0, 3.0, 8.0] {
                        let text = pattern_shader(name, stamp, amount, steps).unwrap();
                        let (colors, places) = picture(&text);
                        assert_eq!((colors.len(), places.len()), (9600, 9600));
                        assert!(places.iter().all(|x| x.is_finite()), "{name} {steps}");
                    }
                }
            }
            let words = pattern_lines(name, 3.0).unwrap();
            assert_eq!(words.len(), 2 * lines.len());
            assert!(words.iter().all(|w| !w.is_empty()));
        }
        assert!(pattern_shader("stone", "letter", 1.0, 0).is_none());
        assert!(pattern_shader("tiles", "stone", 1.0, 0).is_none());
    }

    #[test]
    fn whole_tiles_stay_inside_of_the_stamp() {
        for name in ["tiles", "bricks", "mirrors", "turned", "twist", "waves"] {
            let text = pattern_shader(name, "letter", 4.0, 9).unwrap();
            let (_, places) = picture(&text);
            for four in places.as_chunks::<4>().0 {
                assert!(
                    four[0].abs() < 0.501 && four[1].abs() < 0.501,
                    "{name}: {four:?}"
                );
            }
        }
    }

    #[test]
    fn clouds_change_with_each_round() {
        let pictures = [0, 1, 2].map(|rounds| picture(&warp_shader(rounds, 3.0)).0);
        assert!(pictures[0] != pictures[1] && pictures[1] != pictures[2]);
        // Without strength, only the tint of the push is left.
        picture(&warp_shader(2, 0.0));
    }
}
