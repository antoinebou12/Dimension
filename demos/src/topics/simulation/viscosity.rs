//! Liquids in a channel, and balls that sink.

use super::check;
use algorithms::simulation::viscosity::{Ball, Channel, Flow};
use wasm_bindgen::prelude::*;

/// A channel with a liquid that a page can change.
#[wasm_bindgen]
pub struct ChannelLab {
    channel: Channel,
}

#[wasm_bindgen]
impl ChannelLab {
    /// A channel of a certain width in meters, with honey at rest.
    #[wasm_bindgen(constructor)]
    pub fn new(width: f64, layers: usize) -> Result<ChannelLab, String> {
        check("the width", width, 1e-6..=10.0)?;
        check("the number of layers", layers as f64, 2.0..=1000.0)?;
        Ok(Self {
            channel: Channel::new(Flow::simple(1400.0, 10.0), width, layers),
        })
    }

    /// Sets the liquid: density, yield stress, thickness and power.
    #[wasm_bindgen(js_name = setFlow)]
    pub fn set_flow(
        &mut self,
        density: f64,
        yield_stress: f64,
        thickness: f64,
        power: f64,
    ) -> Result<(), String> {
        self.channel.flow = Flow {
            density: check("the density", density, 1.0..=30_000.0)?,
            yield_stress: check("the yield stress", yield_stress, 0.0..=1e5)?,
            thickness: check("the thickness", thickness, 1e-5..=1e5)?,
            power: check("the power", power, 0.2..=3.0)?,
        };
        Ok(())
    }

    /// Sets the drop of the pressure in pascals per meter, and the speed of the upper wall.
    pub fn drive(&mut self, push: f64, upper_wall: f64) {
        (self.channel.push, self.channel.upper_wall) = (push, upper_wall);
    }

    /// Goes to the flow that does not change anymore.
    pub fn settle(&mut self) -> usize {
        self.channel.settle()
    }

    /// Speed of each layer in meters per second, from the lower to the upper wall.
    pub fn speeds(&self) -> Vec<f64> {
        self.channel.speeds.clone()
    }

    /// Exact speeds of the same layers for a flow that is driven by pressure.
    pub fn exact(&self) -> Vec<f64> {
        let (channel, count) = (&self.channel, self.channel.speeds.len() as f64);
        let at = |i: usize| ((i as f64 + 0.5) / count - 0.5) * channel.width;
        let speed = |i| {
            channel
                .flow
                .channel_speed(channel.width, channel.push, at(i))
        };
        (0..channel.speeds.len()).map(speed).collect()
    }

    /// Stress at the upper wall in pascals.
    #[wasm_bindgen(js_name = wallStress)]
    pub fn wall_stress(&self) -> f64 {
        self.channel.wall_stress()
    }

    /// Stress in pascals for each rate in 1 per second.
    pub fn stresses(&self, rates: &[f64]) -> Vec<f64> {
        rates
            .iter()
            .map(|&rate| self.channel.flow.stress(rate))
            .collect()
    }

    /// How thick the liquid feels at a rate, in pascal seconds.
    pub fn viscosity(&self, rate: f64) -> f64 {
        self.channel.flow.viscosity(rate)
    }
}

/// How a ball sinks in a liquid: its final speed, the one that Stokes alone gives, and the number
/// of Reynolds.
#[wasm_bindgen(js_name = sinkingBall)]
pub fn sinking_ball(
    radius: f64,
    density: f64,
    liquid: f64,
    viscosity: f64,
) -> Result<Vec<f64>, String> {
    check("the radius", radius, 1e-6..=1.0)?;
    check("the density of the ball", density, 0.1..=30_000.0)?;
    check("the density of the liquid", liquid, 0.1..=30_000.0)?;
    check("the viscosity", viscosity, 1e-6..=1e6)?;
    let ball = Ball { radius, density };
    let speed = ball.final_speed(liquid, viscosity);
    let stokes = 2.0 / 9.0 * (density - liquid) * 9.81 * radius * radius / viscosity;
    Ok(vec![speed, stokes, ball.reynolds(liquid, viscosity, speed)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_channel_agrees_with_the_exact_flow() {
        let mut lab = ChannelLab::new(0.01, 80).unwrap();
        lab.set_flow(1000.0, 200.0, 10.0, 1.0).unwrap();
        lab.drive(100_000.0, 0.0);
        lab.settle();
        let (speeds, exact) = (lab.speeds(), lab.exact());
        assert!(
            speeds
                .iter()
                .zip(&exact)
                .all(|(a, b)| (a - b).abs() < 0.01 * exact[40])
        );
        assert!(lab.set_flow(1000.0, -1.0, 10.0, 1.0).is_err());
        assert!(sinking_ball(0.0, 1.0, 1.0, 1.0).is_err());
        let honey = sinking_ball(0.001, 7800.0, 1400.0, 10.0).unwrap();
        assert!(honey[2] < 0.01 && (honey[0] / honey[1] - 1.0).abs() < 0.01);
    }
}
