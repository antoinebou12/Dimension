//! What happens to light at one point: a base of paint or metal, glass, and a clear coat.
//!
//! The microfacet terms are those of [`microfacet`](crate::rendering::microfacet) in `f32`. That
//! model loses the light that hits a second mirror. Here, the reflection is scaled up by what is
//! missing, so a white surface sends back all light: E. Turquin, *Practical Multiple Scattering
//! Compensation for Microfacet Models*, 2019.

use crate::rendering::float3::{F3, circle, f3};
use crate::rendering::microfacet;
use crate::rendering::vector::vec3;
use std::f32::consts::PI;
use std::sync::OnceLock;

/// The narrowest distribution. Below, a square no longer fits into an `f32`.
const NARROW: f32 = 1e-3;
/// Glass that is smoother than this is treated as perfect.
const PERFECT: f32 = 0.0025;

/// Rougher metal and glass blur the light so much that paths find it well.
pub(super) const FOCUSED: f32 = 0.3;

const TABLE: usize = 32;

/// Light that a rough mirror sends back in total: `straight_on · a + b`, by roughness and angle.
fn table() -> &'static [[f32; 2]] {
    static ENERGY: OnceLock<Vec<[f32; 2]>> = OnceLock::new();
    ENERGY.get_or_init(|| {
        const LOOKS: usize = 16;
        let mut all = Vec::with_capacity(TABLE * TABLE);
        for i in 0..TABLE {
            let roughness = i as f64 / (TABLE - 1) as f64;
            let width = microfacet::width_of(roughness).max(f64::from(NARROW));
            for k in 0..TABLE {
                let cos = (k as f64 / (TABLE - 1) as f64).max(2e-3);
                let view = vec3((1.0 - cos * cos).sqrt(), 0.0, cos);
                let (mut a, mut b) = (0.0, 0.0);
                for n in 0..LOOKS * LOOKS {
                    let random = [n % LOOKS, n / LOOKS].map(|v| (v as f64 + 0.5) / LOOKS as f64);
                    let mirror = microfacet::sample_mirror(view, width, random);
                    let light = (-view).reflect(mirror);
                    if light.z > 0.0 {
                        let visible = microfacet::visible_from_both(view, light, width)
                            / microfacet::visible_from(view, width);
                        let edge = (1.0 - view.dot(mirror)).clamp(0.0, 1.0).powi(5);
                        a += (1.0 - edge) * visible;
                        b += edge * visible;
                    }
                }
                all.push([a, b].map(|v| (v / (LOOKS * LOOKS) as f64) as f32));
            }
        }
        all
    })
}

#[inline]
fn energy(roughness: f32, cos: f32) -> [f32; 2] {
    let table = table();
    let last = (TABLE - 1) as f32;
    let (y, x) = (roughness.clamp(0.0, 1.0) * last, cos.clamp(0.0, 1.0) * last);
    let (i, k) = ((y as usize).min(TABLE - 2), (x as usize).min(TABLE - 2));
    let (s, t) = (y - i as f32, x - k as f32);
    let at = |i: usize, k: usize, part: usize| table[i * TABLE + k][part];
    [0, 1].map(|part| {
        let row = |i: usize| at(i, k, part) * (1.0 - t) + at(i, k + 1, part) * t;
        row(i) * (1.0 - s) + row(i + 1) * s
    })
}

/// One layer of tiny mirrors.
#[derive(Clone, Copy)]
struct Mirrors {
    width: f32,
    straight_on: F3,
    /// Makes up for light that would hit a second mirror.
    gain: F3,
    /// Light that comes back in total, seen from the present direction.
    total: F3,
}

impl Mirrors {
    fn new(roughness: f32, straight_on: F3, cos: f32) -> Self {
        let [a, b] = energy(roughness, cos);
        let gain = F3::ONE + straight_on * (1.0 / (a + b) - 1.0);
        Self {
            width: (roughness * roughness).max(NARROW),
            straight_on,
            gain,
            total: ((straight_on * a + F3::ONE * b) * gain).min(F3::ONE),
        }
    }

    #[inline]
    fn hidden(&self, d: F3) -> f32 {
        let square = self.width * self.width * (d.x * d.x + d.y * d.y);
        0.5 * ((1.0 + square / (d.z * d.z)).sqrt() - 1.0)
    }

    #[inline]
    fn distribution(&self, half: F3) -> f32 {
        let square = self.width * self.width;
        let spread = half.x * half.x + half.y * half.y + square * half.z * half.z;
        square / (PI * spread * spread)
    }

    /// Reflected share per solid angle, and the chance that [`mirror`](Self::mirror) leads there.
    #[inline]
    fn reflect(&self, view: F3, light: F3) -> (F3, f32) {
        let half = (view + light).unit();
        let (seen, lit) = (self.hidden(view), self.hidden(light));
        let mirrors = self.distribution(half) / (4.0 * view.z);
        let edge = (1.0 - view.dot(half)).clamp(0.0, 1.0);
        let edge = edge * edge * edge * edge * edge;
        let color = self.straight_on + (F3::ONE - self.straight_on) * edge;
        (
            color * self.gain * (mirrors / (light.z * (1.0 + seen + lit))),
            mirrors / (1.0 + seen),
        )
    }

    /// A mirror that is visible from `view` (Dupuy and Benyoub, 2023).
    #[inline]
    fn mirror(&self, view: F3, random: [f32; 2]) -> F3 {
        let stretched = f3(view.x * self.width, view.y * self.width, view.z).unit();
        let height = (1.0 - random[0]) * (1.0 + stretched.z) - stretched.z;
        let radius = (1.0 - height * height).max(0.0).sqrt();
        let (sin, cos) = circle(random[1]);
        let normal = f3(radius * cos, radius * sin, height) + stretched;
        f3(
            normal.x * self.width,
            normal.y * self.width,
            normal.z.max(1e-6),
        )
        .unit()
    }
}

/// Share of the light that the border of two clear materials reflects (Fresnel's equations).
#[inline]
pub(super) fn fresnel(cos: f32, ratio: f32) -> f32 {
    let sin_square = (1.0 - cos * cos) * ratio * ratio;
    if sin_square >= 1.0 {
        return 1.0;
    }
    let inside = (1.0 - sin_square).sqrt();
    let a = (ratio * cos - inside) / (ratio * cos + inside);
    let b = (cos - ratio * inside) / (cos + ratio * inside);
    0.5 * (a * a + b * b)
}

/// Light with the color 1 fades to `color` within `clear` meters: Beer and Lambert's law.
pub(super) fn fading(color: F3, clear: f32) -> F3 {
    let rate = |c: f32| -c.clamp(1e-4, 1.0).ln() / clear;
    f3(rate(color.x), rate(color.y), rate(color.z))
}

pub(super) fn faded(rate: F3, way: f32) -> F3 {
    let left = |r: f32| (-r * way).min(0.0).exp();
    f3(left(rate.x), left(rate.y), left(rate.z))
}

/// A material at one point, for light that leaves to one direction.
pub(super) struct Surface {
    pub point: F3,
    /// Start of rays to the outside. It lies a little above a coarse mesh with smooth normals.
    pub above: F3,
    /// Normal of the triangle, on the side of the viewer.
    pub flat: F3,
    pub normal: F3,
    frame: [F3; 2],
    pub view: F3,
    pub emission: F3,
    pub opacity: f32,
    pub color: F3,
    pub occlusion: f32,
    base: Mirrors,
    /// Color of the light that comes from below the surface.
    pub paint: F3,
    coat: Mirrors,
    coat_strength: f32,
    /// Share that behaves like clear glass.
    glass: f32,
    tint: F3,
    /// Index of refraction on the side of the viewer, divided by the other one.
    ratio: f32,
    clear: f32,
    pub roughness: f32,
    focuses: bool,
}

/// The numbers that a surface is made of, after all textures.
pub(super) struct Recipe {
    pub point: F3,
    pub above: F3,
    pub flat: F3,
    pub normal: F3,
    /// Unit direction to where the light goes.
    pub toward: F3,
    pub color: F3,
    pub opacity: f32,
    pub emission: F3,
    pub metallic: f32,
    pub roughness: f32,
    pub occlusion: f32,
    pub coat: f32,
    pub coat_roughness: f32,
    pub transmission: f32,
    pub ior: f32,
    pub clear: f32,
    /// The viewer is inside of the body.
    pub inside: bool,
}

/// A direction that a path takes next.
pub(super) struct Turn {
    pub direction: F3,
    /// Share of the light from there that arrives, divided by the chance.
    pub weight: F3,
    /// Chance per solid angle. It is infinite for a perfect mirror.
    pub chance: f32,
    /// The way goes through glass.
    pub through: bool,
}

impl Surface {
    pub fn new(r: Recipe) -> Self {
        let (a, b) = r.normal.frame();
        let view = f3(r.toward.dot(a), r.toward.dot(b), r.toward.dot(r.normal));
        let clear = ((r.ior - 1.0) / (r.ior + 1.0)).powi(2);
        let straight_on = (F3::ONE * clear).mix(r.color, r.metallic);
        let base = Mirrors::new(r.roughness, straight_on, view.z);
        let coat = if r.coat > 0.0 {
            Mirrors::new(r.coat_roughness, F3::ONE * 0.04, view.z)
        } else {
            base
        };
        let glass = r.transmission * (1.0 - r.metallic);
        Self {
            point: r.point,
            above: r.above,
            flat: r.flat,
            normal: r.normal,
            frame: [a, b],
            view,
            emission: r.emission,
            opacity: r.opacity,
            color: r.color,
            occlusion: r.occlusion,
            paint: r.color * (F3::ONE - base.total) * (1.0 - r.metallic),
            base,
            coat,
            coat_strength: r.coat,
            glass,
            // Light passes a body twice, so each time takes the root of its color.
            tint: if r.clear <= 0.0 {
                f3(r.color.x.sqrt(), r.color.y.sqrt(), r.color.z.sqrt())
            } else {
                F3::ONE
            },
            ratio: if r.inside { r.ior } else { 1.0 / r.ior },
            clear: r.clear,
            roughness: r.roughness,
            focuses: r.roughness <= FOCUSED && r.metallic.max(glass) > 0.5,
        }
    }

    #[inline]
    fn to_local(&self, d: F3) -> F3 {
        f3(
            d.dot(self.frame[0]),
            d.dot(self.frame[1]),
            d.dot(self.normal),
        )
    }

    #[inline]
    fn to_world(&self, d: F3) -> F3 {
        self.frame[0] * d.x + self.frame[1] * d.y + self.normal * d.z
    }

    /// Whether light from lamps can be collected by rays to the lamps.
    #[inline]
    pub fn asks_lamps(&self) -> bool {
        self.glass < 1.0 || self.base.width > PERFECT || self.coat_strength > 0.0
    }

    /// Whether the surface shows a sharp picture of its surroundings.
    #[inline]
    pub fn is_sharp(&self) -> bool {
        self.base.width < 0.06 || self.coat_strength > 0.0 && self.coat.width < 0.06
    }

    /// Whether light keeps together here, so that it makes bright patterns elsewhere: polished
    /// metal and clear glass.
    #[inline]
    pub fn focuses(&self) -> bool {
        self.focuses
    }

    /// How much closer together the light is after a perfect turn from the viewer to `direction`,
    /// where the numbers of glass count the square of its index.
    pub fn squeeze(&self, direction: F3) -> f32 {
        let cos = direction.dot(self.normal);
        let bend = if cos < 0.0 {
            self.ratio * self.ratio
        } else {
            1.0
        };
        bend * self.view.z / cos.abs().max(1e-6)
    }

    /// Light below the coat that reaches the eye.
    #[inline]
    fn below(&self) -> f32 {
        1.0 - self.coat_strength * self.coat.total.x
    }

    /// Share of the light that the smooth part of the surface reflects in total.
    pub fn mirrored(&self) -> F3 {
        self.base.total * (self.below() * (1.0 - self.glass)) + self.coat.total * self.coat_strength
    }

    /// The same for the paint below it.
    pub fn painted(&self) -> F3 {
        self.paint * (self.below() * (1.0 - self.glass))
    }

    /// Shares of the random choices between coat, mirrors and paint.
    #[inline]
    fn shares(&self) -> [f32; 3] {
        let below = self.below();
        let coat = self.coat_strength * self.coat.total.x;
        let mirrors = below * self.base.total.brightness();
        let paint = below * self.paint.brightness();
        let sum = coat + mirrors + paint;
        if sum > 0.0 {
            [coat / sum, mirrors / sum, paint / sum]
        } else {
            [0.0, 0.0, 1.0]
        }
    }

    /// Light from `direction` that goes to the viewer, with the cosine, and the chance that
    /// [`turn`](Self::turn) picks this direction. Perfect glass is left out, because no other ray
    /// ever finds its one direction.
    #[inline]
    pub fn reflect(&self, direction: F3) -> (F3, f32) {
        let light = self.to_local(direction);
        let (mut sum, mut chance) = (F3::ZERO, 0.0);
        if self.glass > 0.0 && self.base.width > PERFECT {
            let (color, density) = self.through(light);
            sum += color * (density * self.glass);
            chance += density * self.glass;
        }
        if self.glass < 1.0 && light.z > 0.0 {
            let part = 1.0 - self.glass;
            let shares = self.shares();
            let below = self.below();
            let (color, density) = self.base.reflect(self.view, light);
            let mut all = (color + self.paint * (1.0 / PI)) * below;
            let mut likely = shares[1] * density + shares[2] * light.z * (1.0 / PI);
            if self.coat_strength > 0.0 {
                let (color, density) = self.coat.reflect(self.view, light);
                all += color * self.coat_strength;
                likely += shares[0] * density;
            }
            sum += all * (light.z * part);
            chance += likely * part;
        }
        (sum, chance)
    }

    /// Color and chance of rough glass. Light that a tilted mirror sends to the wrong side is
    /// folded back to the right one, so that glass loses no light.
    #[inline]
    fn through(&self, light: F3) -> (F3, f32) {
        let folded = f3(light.x, light.y, -light.z);
        if light.z > 0.0 {
            (F3::ONE, self.bounced(light) + self.bounced(folded))
        } else {
            (self.tint, self.bent(light) + self.bent(folded))
        }
    }

    /// Chance that a tiny mirror of rough glass reflects to `light`.
    #[inline]
    fn bounced(&self, light: F3) -> f32 {
        let half = (self.view + light).unit_or(F3::ZERO);
        if half.z <= 0.0 {
            return 0.0;
        }
        let density = self.base.distribution(half) / (4.0 * self.view.z);
        density * fresnel(self.view.dot(half), self.ratio) / (1.0 + self.base.hidden(self.view))
    }

    /// Chance that a tiny mirror of rough glass lets light pass to `light`.
    #[inline]
    fn bent(&self, light: F3) -> f32 {
        let other = 1.0 / self.ratio;
        let half = (self.view + light * other).unit_or(F3::ZERO);
        let half = if half.z < 0.0 { -half } else { half };
        let (seen, gone) = (self.view.dot(half), light.dot(half));
        if seen <= 0.0 || gone >= 0.0 {
            return 0.0;
        }
        let spread = seen + gone * other;
        let density = self.base.distribution(half) * seen / self.view.z;
        let turn = -gone * other * other / (spread * spread).max(1e-12);
        density * turn * (1.0 - fresnel(seen, self.ratio)) / (1.0 + self.base.hidden(self.view))
    }

    pub fn is_glass(&self) -> bool {
        self.glass > 0.0
    }

    /// The viewer is inside of the body.
    pub fn is_inside(&self) -> bool {
        self.ratio > 1.0
    }

    /// What takes light away on the way that starts here, after `now` on the way to here.
    pub fn next_fading(&self, direction: F3, now: Option<F3>) -> Option<F3> {
        if self.glass > 0.0 && direction.dot(self.normal) < 0.0 {
            self.fading().filter(|_| !self.is_inside())
        } else {
            now
        }
    }

    /// How strongly the inside takes light away, per meter, if the way through it counts.
    pub fn fading(&self) -> Option<F3> {
        (self.glass > 0.0 && self.clear > 0.0).then(|| fading(self.color, self.clear))
    }

    /// The direction behind the surface after a mirror along `half`, or nothing.
    #[inline]
    fn bend(&self, half: F3) -> Option<F3> {
        let cos = self.view.dot(half);
        let sin_square = (1.0 - cos * cos) * self.ratio * self.ratio;
        (sin_square < 1.0).then(|| {
            let inside = (1.0 - sin_square).sqrt();
            (half * (self.ratio * cos - inside) - self.view * self.ratio).unit()
        })
    }

    /// The perfect ways of light through smooth glass: reflected and bent, with their shares.
    pub fn glass_ways(&self) -> Option<[(F3, F3); 2]> {
        if self.glass <= 0.0 {
            return None;
        }
        let up = f3(0.0, 0.0, 1.0);
        let part = fresnel(self.view.z, self.ratio);
        let back = f3(-self.view.x, -self.view.y, self.view.z);
        let bent = self.bend(up).unwrap_or(back);
        Some([
            (self.to_world(back), F3::ONE * (part * self.glass)),
            (self.to_world(bent), self.tint * ((1.0 - part) * self.glass)),
        ])
    }

    /// The direction of a perfect mirror.
    pub fn mirror_way(&self) -> F3 {
        self.to_world(f3(-self.view.x, -self.view.y, self.view.z))
    }

    /// A random next direction.
    #[inline]
    pub fn turn(&self, choice: f32, random: [f32; 2]) -> Option<Turn> {
        let light = if choice < self.glass {
            let choice = choice / self.glass;
            let perfect = self.base.width <= PERFECT;
            let half = if perfect {
                f3(0.0, 0.0, 1.0)
            } else {
                self.base.mirror(self.view, random)
            };
            let part = fresnel(self.view.dot(half), self.ratio);
            let back = choice < part;
            let light = if back {
                half * (2.0 * self.view.dot(half)) - self.view
            } else {
                self.bend(half)?
            };
            let light = f3(
                light.x,
                light.y,
                light.z.abs().copysign(if back { 1.0 } else { -1.0 }),
            );
            if perfect {
                return Some(Turn {
                    direction: self.to_world(light),
                    weight: if back { F3::ONE } else { self.tint },
                    chance: f32::INFINITY,
                    through: !back,
                });
            }
            light
        } else {
            let choice = (choice - self.glass) / (1.0 - self.glass);
            let [coat, mirrors, _] = self.shares();
            let light = if choice < coat + mirrors {
                let layer = if choice < coat {
                    &self.coat
                } else {
                    &self.base
                };
                let half = layer.mirror(self.view, random);
                half * (2.0 * self.view.dot(half)) - self.view
            } else {
                let radius = random[0].sqrt();
                let (sin, cos) = circle(random[1]);
                f3(
                    radius * cos,
                    radius * sin,
                    (1.0 - random[0]).max(1e-9).sqrt(),
                )
            };
            if light.z <= 1e-6 {
                return None;
            }
            light
        };
        let direction = self.to_world(light).unit();
        let (color, chance) = self.reflect(direction);
        (chance > 0.0 && chance.is_finite()).then(|| Turn {
            direction,
            weight: color * (1.0 / chance),
            chance,
            through: choice < self.glass && light.z < 0.0,
        })
    }
}
