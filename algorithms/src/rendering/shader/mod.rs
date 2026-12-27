//! A small shader language that runs on the processor, and shows what every line does.
//!
//! A fragment shader is a program that gets the place of one pixel and returns its color. It runs
//! once for each pixel and knows nothing about the others. This module reads a useful part of GLSL,
//! the language of WebGL, and runs it for groups of pixels at the same time, like a graphics card.
//! A graphics card hides everything between the place and the color. Here, one can look at the
//! values of any line, for one pixel or for the whole picture.
//!
//! The language has `float`, `int`, `bool`, `vec2` to `vec4` and `mat2`, own functions, `if`,
//! `for`, `? :`, `#define` for names, and the usual functions such as `mix` and `smoothstep`. It
//! has no arrays, no textures and no `out` parameters. Like on a graphics card, functions must not
//! call themselves.
//!
//! Source: Khronos Group, *The OpenGL ES Shading Language, version 1.00*, 2009.

mod machine;
mod syntax;

use machine::{LANES, Machine, Seen, Watch};
use syntax::Program;
pub use syntax::{Problem, Type};

/// What a shader gets to know, besides the place of its pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inputs {
    /// Width and height of the picture in pixels, `u_resolution`.
    pub size: [usize; 2],
    /// Seconds since the start, `u_time`.
    pub time: f32,
    /// Place of the pointer in pixels from the lower left corner, `u_mouse`.
    pub mouse: [f32; 2],
}

/// One line that ran for a pixel, and the value that it left.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// Line in the text, counted from 1.
    pub line: usize,
    /// The variable, or `return`, or `if` with 1 for yes and 0 for no.
    pub name: String,
    /// Says how many of the numbers in `value` count.
    pub size: Type,
    /// The value after the line.
    pub value: [f32; 4],
}

/// The values of one line for all pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    /// Four numbers per pixel, row by row from the top.
    pub values: Vec<f32>,
    /// Which pixels ran the line.
    pub ran: Vec<bool>,
    /// Says how many of the four numbers count. `Void` if no pixel ran the line.
    pub size: Type,
}

/// A shader that is ready to run.
#[derive(Debug, Clone)]
pub struct Shader {
    program: Program,
    machine: Machine,
}

impl Shader {
    /// Reads the text of a shader.
    ///
    /// # Errors
    ///
    /// The first [`Problem`] in the text, with its line.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::rendering::shader::{Inputs, Shader};
    ///
    /// let mut shader = Shader::compile(
    ///     "uniform vec2 u_resolution;
    ///      void main() {
    ///          vec2 place = gl_FragCoord.xy / u_resolution;
    ///          gl_FragColor = vec4(place.x, 0.0, 0.0, 1.0);
    ///      }",
    /// )?;
    /// let mut pixels = vec![0; 4 * 2];
    /// shader.paint(&Inputs { size: [2, 1], time: 0.0, mouse: [0.0; 2] }, &mut pixels)?;
    /// // The middles of the two pixels are at 1/4 and 3/4.
    /// assert_eq!(pixels, [64, 0, 0, 255, 191, 0, 0, 255]);
    ///
    /// let error = Shader::compile("void main() {\n  float x = 1;\n}").unwrap_err();
    /// assert_eq!(error.to_string(), "Line 2: x is a float, but the value is an int. Write 1.0 instead of 1");
    /// # Ok::<(), algorithms::rendering::shader::Problem>(())
    /// ```
    pub fn compile(text: &str) -> Result<Self, Problem> {
        let program = syntax::read(text)?;
        Ok(Self {
            program,
            machine: Machine::default(),
        })
    }

    /// Computes red, green, blue and opacity of all pixels, row by row from the top.
    ///
    /// # Errors
    ///
    /// A [`Problem`] if a loop does not end.
    ///
    /// # Panics
    ///
    /// If `colors` does not have four numbers per pixel.
    pub fn paint(&mut self, inputs: &Inputs, colors: &mut [u8]) -> Result<(), Problem> {
        let [width, height] = inputs.size;
        assert_eq!(
            colors.len(),
            4 * width * height,
            "four numbers for each pixel"
        );
        for first in (0..width * height).step_by(LANES) {
            let rows = self
                .machine
                .run(&self.program, inputs, first, &mut Watch::Nothing)?;
            for (k, row) in rows.iter().enumerate() {
                for (i, value) in row[..LANES.min(width * height - first)].iter().enumerate() {
                    // The cast also turns "not a number" into 0.
                    colors[4 * from_top(first + i, inputs.size) + k] = (value * 255.0 + 0.5) as u8;
                }
            }
        }
        Ok(())
    }

    /// Operations on single numbers that the last group of pixels needed, for each pixel. Pixels
    /// that skip a branch of an `if` still count, because their group runs it.
    #[must_use]
    pub const fn work(&self) -> usize {
        self.machine.work
    }

    /// The values that all pixels had after a line. In a loop, it is the last round.
    ///
    /// # Errors
    ///
    /// A [`Problem`] if a loop does not end.
    pub fn layer(&mut self, inputs: &Inputs, line: usize) -> Result<Layer, Problem> {
        let count = inputs.size[0] * inputs.size[1];
        let mut out = Layer {
            values: vec![0.0; 4 * count],
            ran: vec![false; count],
            size: Type::Void,
        };
        for first in (0..count).step_by(LANES) {
            let mut seen = Seen::new();
            self.machine.run(
                &self.program,
                inputs,
                first,
                &mut Watch::Line(line, &mut seen),
            )?;
            if seen.size != Type::Void {
                out.size = seen.size;
            }
            let used = LANES.min(count - first);
            for (i, ran) in seen.ran[..used].iter().enumerate() {
                out.ran[from_top(first + i, inputs.size)] = *ran;
            }
            for (k, row) in seen.values.iter().enumerate() {
                for (i, value) in row[..used].iter().enumerate() {
                    out.values[4 * from_top(first + i, inputs.size) + k] = *value;
                }
            }
        }
        Ok(out)
    }

    /// All steps of one pixel, given by its column and its row from the bottom.
    ///
    /// # Errors
    ///
    /// A [`Problem`] if a loop does not end.
    pub fn trace(
        &mut self,
        inputs: &Inputs,
        [column, row]: [usize; 2],
    ) -> Result<Vec<Step>, Problem> {
        let mut steps = Vec::new();
        let pixel = row * inputs.size[0] + column;
        self.machine.run(
            &self.program,
            inputs,
            pixel,
            &mut Watch::Pixel(0, &mut steps),
        )?;
        Ok(steps)
    }
}

/// Shaders count rows from the bottom, and pictures from the top.
const fn from_top(pixel: usize, [width, height]: [usize; 2]) -> usize {
    (height - 1 - pixel / width) * width + pixel % width
}
