// What all shaders of the rigid solver share. It goes in front of each of them.

const COLORS = 32u;
const NONE = 0xffffffffu;

// Places in the list `found`.
const PAIRS = 0u;
const CONTACTS = 1u;
const DEPTH = 2u;    // deepest overlap in micrometers
const WAITING = 3u;  // contacts that got no color in this step
const USED = 4u;     // colors

struct World {
  gravity: vec3f,
  time: f32,       // seconds of one substep
  soft: vec3f,     // spring of a contact: speed per depth, share of the mass, share of the old push
  friction: f32,
  hard: vec3f,     // the same for contacts with things that cannot move
  cell: f32,       // side of a cell of the grid
  big: u32,        // the first bodies are too large for the grid
  buckets: u32,    // a power of two
  margin: f32,     // contacts are found this far before the touch
  step: f32,       // seconds until bodies look for contacts again
  fastest: f32,    // like the drag of air, it keeps falling things from getting too fast
  drag: f32,       // share of the spin that is lost per second
  out: f32,        // speed at which bodies are pushed out of each other at most
}

struct Body {
  place: vec3f,
  lightness: f32,  // 1 / mass, and 0 for things that nothing can push
  turn: vec4f,
  speed: vec3f,
  spin: vec3f,
}

struct Point {
  on_a: vec3f,     // seen from the body, and for balls from the middle without its turn
  push: f32,
  on_b: vec3f,
  rub: vec3f,
}

struct Contact {
  a: u32,
  b: u32,
  count: u32,
  color: u32,
  normal: vec3f,   // from a to b
  points: array<Point, 4>,
}

fn rotate(q: vec4f, v: vec3f) -> vec3f {
  let t = 2.0 * cross(q.xyz, v);
  return v + q.w * t + cross(q.xyz, t);
}

fn unrotate(q: vec4f, v: vec3f) -> vec3f {
  return rotate(vec4f(-q.xyz, q.w), v);
}

fn axes(q: vec4f) -> mat3x3f {
  return mat3x3f(rotate(q, vec3f(1, 0, 0)), rotate(q, vec3f(0, 1, 0)), rotate(q, vec3f(0, 0, 1)));
}

/// Shapes are half sides with w = 1 for boxes, and a radius with w = 0 for balls.
fn is_ball(shape: vec4f) -> bool {
  return shape.w == 0.0;
}
