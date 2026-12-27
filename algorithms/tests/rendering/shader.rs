use algorithms::rendering::shader::{Inputs, Shader, Step, Type};

const SIZE: [usize; 2] = [23, 17];
const INPUTS: Inputs = Inputs {
    size: SIZE,
    time: 0.7,
    mouse: [5.0, 9.0],
};

/// Runs `body` for all pixels and returns what it left in `out`, with the place of the pixel.
fn values(before: &str, body: &str) -> Vec<([f32; 2], [f32; 4])> {
    let text = format!(
        "uniform vec2 u_resolution; uniform float u_time;\n{before}\nvoid main() {{\n\
         vec2 p = gl_FragCoord.xy / 4.0 - vec2(2.0, 1.5); vec4 result = vec4(0.0);\n{body}\nresult = result;\n}}"
    );
    let line = text.lines().count() - 1;
    let mut shader = Shader::compile(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    let layer = shader.layer(&INPUTS, line).unwrap();
    assert!(layer.ran.iter().all(|&ran| ran));
    let place = |i: usize| {
        let (x, y) = (i % SIZE[0], SIZE[1] - 1 - i / SIZE[0]);
        [(x as f32 + 0.5) / 4.0 - 2.0, (y as f32 + 0.5) / 4.0 - 1.5]
    };
    let parts = layer.values.as_chunks::<4>().0.iter();
    parts.enumerate().map(|(i, v)| (place(i), *v)).collect()
}

fn check(before: &str, body: &str, expected: impl Fn(f32, f32) -> [f32; 4]) {
    for ([x, y], found) in values(before, body) {
        let wanted = expected(x, y);
        for (a, b) in found.iter().zip(wanted) {
            assert!(
                (a - b).abs() <= 1e-4 * b.abs().max(1.0),
                "{body} at {x}, {y}: {found:?}, not {wanted:?}"
            );
        }
    }
}

#[test]
fn functions_do_what_the_specification_says() {
    type Case = (&'static str, fn(f32, f32) -> f32);
    let cases: &[Case] = &[
        ("sin(p.x) * cos(p.y) + tan(p.x * 0.3)", |x, y| {
            x.sin() * y.cos() + (x * 0.3).tan()
        }),
        ("fract(p.x) + floor(p.y) - ceil(p.x)", |x, y| {
            x - x.floor() + y.floor() - x.ceil()
        }),
        ("mod(p.x, 0.7) + mod(p.y, -0.7)", |x, y| {
            x.rem_euclid(0.7) + (y - -0.7 * (y / -0.7).floor())
        }),
        ("step(0.3, p.x) + sign(p.y) * abs(p.x)", |x, y| {
            f32::from(x >= 0.3) + y.signum() * x.abs()
        }),
        ("smoothstep(-1.0, 1.0, p.x)", |x, _| {
            let t = (x.clamp(-1.0, 1.0) + 1.0) / 2.0;
            t * t * (3.0 - 2.0 * t)
        }),
        ("smoothstep(1.0, -1.0, p.x)", |x, _| {
            let t = (1.0 - x.clamp(-1.0, 1.0)) / 2.0;
            t * t * (3.0 - 2.0 * t)
        }),
        ("mix(p.x, p.y, 0.25) + clamp(p.x, -0.5, 0.5)", |x, y| {
            0.75 * x + 0.25 * y + x.clamp(-0.5, 0.5)
        }),
        ("atan(p.y, p.x) + atan(p.x)", |x, y| y.atan2(x) + x.atan()),
        ("length(p) + distance(p, vec2(1.0, 0.0))", |x, y| {
            x.hypot(y) + (x - 1.0).hypot(y)
        }),
        ("dot(p, vec2(2.0, 3.0)) + pow(abs(p.x), 1.5)", |x, y| {
            2.0 * x + 3.0 * y + x.abs().powf(1.5)
        }),
        (
            "exp(p.x) + log(abs(p.y)) + exp2(p.y) + log2(abs(p.x))",
            |x, y| x.exp() + y.abs().ln() + y.exp2() + x.abs().log2(),
        ),
        ("sqrt(abs(p.x)) + inversesqrt(abs(p.y))", |x, y| {
            x.abs().sqrt() + 1.0 / y.abs().sqrt()
        }),
        (
            "asin(sin(p.x) * 0.9) + acos(p.y * 0.2) + radians(p.x) + degrees(p.y)",
            |x, y| (x.sin() * 0.9).asin() + (y * 0.2).acos() + x.to_radians() + y.to_degrees(),
        ),
        ("min(p.x, p.y) - max(p.x, 0.1)", |x, y| {
            x.min(y) - x.max(0.1)
        }),
        // Signs bind as in arithmetic, and from left to right.
        ("1.0 - p.x - 2.0 * p.y / 4.0 - -p.x", |_, y| 1.0 - y / 2.0),
        (
            "p.x < p.y && !(p.x > 0.0) || p.y == p.y && p.x != p.x ? 1.0 : 2.0",
            |x, y| {
                if x < y && x <= 0.0 { 1.0 } else { 2.0 }
            },
        ),
        ("u_time + u_resolution.y", |_, _| 17.7),
        (".5e1 + 2.", |_, _| 7.0),
        ("float(7 / 2) + float(int(p.x))", |x, _| 3.0 + x.trunc()),
    ];
    for (text, f) in cases {
        check("", &format!("result.x = {text};"), |x, y| {
            [f(x, y), 0.0, 0.0, 0.0]
        });
    }
}

#[test]
fn vectors_and_matrices_work_as_a_whole() {
    check("", "result = vec4(p, vec2(3.0)).wzyx * 2.0;", |x, y| {
        [6.0, 6.0, 2.0 * y, 2.0 * x]
    });
    check(
        "",
        "result.zx = p; result.a -= 1.0; result.rb *= vec2(2.0, 3.0);",
        |x, y| [2.0 * y, 0.0, 3.0 * x, -1.0],
    );
    check(
        "",
        "vec3 a = vec3(p, 1.0); result.xyz = cross(a, vec3(0.0, 1.0, 2.0));",
        |x, y| [2.0 * y - 1.0, -2.0 * x, x, 0.0],
    );
    check(
        "",
        "result.xy = normalize(p); result.zw = reflect(p, vec2(0.0, 1.0));",
        |x, y| [x / x.hypot(y), y / x.hypot(y), x, -y],
    );
    // Columns come first: this matrix turns by a quarter to the left.
    check(
        "",
        "mat2 m = mat2(0.0, 1.0, -1.0, 0.0); result = vec4(m * p, p * m);",
        |x, y| [-y, x, y, -x],
    );
    check(
        "",
        "mat2 m = mat2(1.0, 2.0, 3.0, 4.0); m *= mat2(5.0, 6.0, 7.0, 8.0); result.xy = m * p;",
        |x, y| [23.0 * x + 31.0 * y, 34.0 * x + 46.0 * y, 0.0, 0.0],
    );
    check(
        "",
        "result.xy = mat2(2.0) * p; result.zw = vec2(vec3(7.0, 8.0, 9.0));",
        |x, y| [2.0 * x, 2.0 * y, 7.0, 8.0],
    );
}

/// Pixels of the same group take different ways through the program. The slow version runs each
/// pixel alone, as one would write it in Rust.
#[test]
fn pixels_of_a_group_can_go_different_ways() {
    let before = "
        #define HALF 0.5
        float bent(float x) {
            if (x < -HALF) return -1.0;
            if (x < HALF) { x *= 2.0; return x; } else { if (x > 1.5) { return 9.0; } }
            return 1.0 + bent(1.0, x);
        }";
    // A function can have the name of another one with other parameters, but not call itself.
    let other = "float bent(float a, float x) { return a * x; }";
    let bent = |x: f32| match x {
        x if x < -0.5 => -1.0,
        x if x < 0.5 => 2.0 * x,
        x if x > 1.5 => 9.0,
        x => 1.0 + x,
    };
    check(
        &format!("{other}\n{before}"),
        "result.x = bent(p.x) + bent(bent(p.y));",
        |x, y| [bent(x) + bent(bent(y)), 0.0, 0.0, 0.0],
    );

    // How long a point stays close to the center, as in the picture of Mandelbrot.
    let body = "
        vec2 z = vec2(0.0);
        for (int i = 0; i < 30; i++) {
            if (i == 3 && p.y > 0.0) continue;
            z = vec2(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + p;
            if (dot(z, z) > 4.0) { result.y = float(i); break; }
            for (int j = 0; j < 4; j++) { if (j == 2) break; result.z += p.x; }
            result.x += 1.0;
        }";
    check("", body, |x, y| {
        let (mut z, mut out) = ([0.0_f32; 2], [0.0; 4]);
        for i in 0..30 {
            if i == 3 && y > 0.0 {
                continue;
            }
            z = [z[0] * z[0] - z[1] * z[1] + x, 2.0 * z[0] * z[1] + y];
            if z[0] * z[0] + z[1] * z[1] > 4.0 {
                out[1] = i as f32;
                break;
            }
            out[2] += 2.0 * x;
            out[0] += 1.0;
        }
        out
    });
}

#[test]
fn a_pixel_shows_every_step() {
    let text = "void main() {
        vec2 p = gl_FragCoord.xy;
        float sum = 0.0;
        for (int i = 0; i < 2; i++) {
            sum += p.x;
        }
        if (p.x > 3.0) {
            sum = -1.0;
        }
        gl_FragColor = vec4(sum);
    }";
    let mut shader = Shader::compile(text).unwrap();
    let steps = shader.trace(&INPUTS, [2, 4]).unwrap();
    let step = |line, name: &str, size, value| Step {
        line,
        name: name.to_owned(),
        size,
        value,
    };
    let expected = [
        step(2, "p", Type::Vec2, [2.5, 4.5, 0.0, 0.0]),
        step(3, "sum", Type::Float, [0.0; 4]),
        step(4, "i", Type::Int, [0.0; 4]),
        step(5, "sum", Type::Float, [2.5, 0.0, 0.0, 0.0]),
        step(5, "sum", Type::Float, [5.0, 0.0, 0.0, 0.0]),
        step(7, "if", Type::Bool, [0.0; 4]),
        step(10, "gl_FragColor", Type::Vec4, [5.0; 4]),
    ];
    assert_eq!(steps, expected);
    // The line in the branch ran for some pixels only, and the last line has the color of the picture.
    let layer = shader.layer(&INPUTS, 8).unwrap();
    assert_eq!(
        layer.ran.iter().filter(|&&ran| ran).count(),
        (SIZE[0] - 3) * SIZE[1]
    );
    let last = shader.layer(&INPUTS, 10).unwrap();
    let mut colors = vec![0; 4 * SIZE[0] * SIZE[1]];
    shader.paint(&INPUTS, &mut colors).unwrap();
    for (color, value) in colors.iter().zip(&last.values) {
        assert_eq!(*color, (value * 255.0 + 0.5) as u8);
    }
}

#[test]
fn mistakes_are_named_with_their_line() {
    let inside = |line: &str| format!("void main() {{\n  vec2 p = gl_FragCoord.xy;\n{line}\n}}");
    let cases = [
        ("  float x = 1;", 3, "Write 1.0 instead of 1"),
        ("  float x = 1.0 + 1;", 3, "Write 1.0 instead of 1"),
        ("  p = sin(1);", 3, "no function sin(int)"),
        ("  float x = 1.0", 3, "; is missing before }"),
        ("  p.x = q;", 3, "nothing has the name q"),
        ("  p.z = 1.0;", 3, "a vec2 has no part .z"),
        ("  p.xr = p;", 3, "a vec2 has no part .xr"),
        ("  p.xx = p;", 3, "stands twice"),
        (
            "  vec3 c = vec3(p);",
            3,
            "a vec3 needs 3 numbers, and here are 2",
        ),
        ("  gl_FragCoord.x = 1.0;", 3, "cannot change"),
        ("  const float a = 1.0; a = 2.0;", 3, "a cannot change"),
        ("  if (p.x) { }", 3, "if needs a comparison"),
        ("  p + p;", 3, "does nothing with it"),
        ("  sin(p.x) = 1.0;", 3, "has to be a variable"),
        ("  break;", 3, "only works in a loop"),
        ("  return 1.0;", 3, "returns void, not float"),
        ("  float a = p[0];", 3, "p.x or p.y"),
        (
            "  { float a = 1.0; }\n  p.x = a;",
            4,
            "nothing has the name a",
        ),
        ("  p = $;", 3, "the sign $"),
        ("  /* no end", 3, "comment has no end"),
    ];
    for (line, at, message) in cases {
        let problem = Shader::compile(&inside(line)).unwrap_err();
        assert!(
            problem.line == at && problem.message.contains(message),
            "{line}: {problem}"
        );
    }
    let files = [
        ("", "no function main"),
        (
            "float f() { return f(); } void main() { }",
            "no function f()",
        ),
        (
            "float f(float x) { if (x > 0.0) { return x; } } void main() { }",
            "every way through",
        ),
        ("uniform sampler2D u_picture; void main() { }", "only sends"),
        ("#include <x>\nvoid main() { }", "only #define"),
        ("hello", "with its type"),
    ];
    for (text, message) in files {
        let problem = Shader::compile(text).unwrap_err();
        assert!(problem.message.contains(message), "{text}: {problem}");
    }
}

#[test]
fn no_text_can_stop_the_program() {
    // Brackets that are far too deep, and values that would double in size with each call.
    for (open, close) in [
        ("(", ")"),
        ("-", ""),
        ("length(", ")"),
        ("normalize(", ")"),
        ("!", ""),
    ] {
        let text = format!(
            "void main() {{ float x = {}1.0{}; }}",
            open.repeat(9000),
            close.repeat(9000)
        );
        assert!(Shader::compile(&text).is_err());
        let text = format!(
            "void main() {{ gl_FragColor.x = {}1.0{}; }}",
            open.repeat(40),
            close.repeat(40)
        );
        if let Ok(mut shader) = Shader::compile(&text) {
            shader
                .paint(&INPUTS, &mut vec![0; 4 * SIZE[0] * SIZE[1]])
                .unwrap();
        }
    }
    assert!(Shader::compile(&format!("void main() {{ {} }}", "{".repeat(9000))).is_err());
    assert!(Shader::compile(&format!("void main() {{ {} }}", "if (true) ".repeat(9000))).is_err());
    assert!(
        Shader::compile(&format!(
            "void main() {{ float x = {}1.0; }}",
            "true ? 1.0 : ".repeat(9000)
        ))
        .is_err()
    );

    let mut endless =
        Shader::compile("void main() { for (int i = 0; i < 2; i += 0) { } }").unwrap();
    let problem = endless
        .paint(&INPUTS, &mut vec![0; 4 * SIZE[0] * SIZE[1]])
        .unwrap_err();
    assert!(problem.message.contains("too long"));

    // Cut a good shader and swap its words. Whatever comes out, there is no panic.
    let good = "float f(vec2 p, float r) { for (int i = 0; i < 3; i++) { p.xy *= mat2(0.8, 0.6, -0.6, 0.8); } return length(p) - r; }
        void main() { vec3 c = vec3(0.0); if (f(gl_FragCoord.xy, 1.0) < 0.5) { c.rg = vec2(1.0); } gl_FragColor = vec4(c, 1.0); }";
    let words: Vec<&str> = good
        .split_inclusive([' ', '(', ')', ';', '.', ','])
        .collect();
    let mut seed = 1_u32;
    let mut roll = |n: usize| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize % n
    };
    let mut fine = 0;
    for _ in 0..4000 {
        let mut mixed = words.clone();
        for _ in 0..=roll(3) {
            let (a, b) = (roll(mixed.len()), roll(mixed.len()));
            if roll(2) == 0 {
                mixed.swap(a, b)
            } else {
                mixed[a] = words[b]
            }
        }
        mixed.truncate(mixed.len() - if roll(4) == 0 { roll(mixed.len()) } else { 0 });
        if let Ok(mut shader) = Shader::compile(&mixed.concat()) {
            fine += 1;
            // Loops may run too long now, but they stop.
            let _ = shader.paint(
                &Inputs {
                    size: [2, 2],
                    ..INPUTS
                },
                &mut [0; 16],
            );
        }
    }
    assert!(fine > 20, "{fine} of the mixed shaders still work");
}
