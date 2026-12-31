// Water of particles that never look at each other: they hand mass and momentum to a grid, and read
// the motion back (MLS-MPM). Lengths are in cells, and times in seconds.

struct Tank {
  nodes: vec3u,        // of the grid along each side
  edge: f32,           // the walls stand this many cells inside of the grid
  gravity: vec3f,
  time: f32,           // seconds of a substep
  pillar: vec4f,       // x, z and radius, 0 for no pillar
  wall: f32,           // place of the left wall, which can move
  wall_speed: f32,
  full: f32,           // particles in a cell of calm water
  sound: f32,          // speed of sound, squared
  thickness: f32,      // viscosity
  fastest: f32,
}

struct Drop {
  place: vec3f,
  crowd: f32,          // particles per cell around it
  speed: vec3f,
  swirl: mat3x3f,      // how the speed changes around it
}

@group(0) @binding(0) var<uniform> tank: Tank;
@group(0) @binding(1) var<storage, read_write> drops: array<Drop>;
@group(0) @binding(2) var<storage, read_write> shares: array<atomic<i32>>;  // momentum and mass of each node
@group(0) @binding(3) var<storage, read_write> flow: array<vec4f>;          // speed of each node, and its crowd
@group(0) @binding(4) var<storage, read_write> cells: array<u32>;
@group(0) @binding(5) var<storage, read> order: array<u32>;
@group(0) @binding(6) var<storage, read_write> sorted: array<Drop>;

/// Atomic adding only knows whole numbers, so this many of them make a 1.
const WHOLE = 524288.0;

fn node(at: vec3u) -> u32 {
  return at.x + tank.nodes.x * (at.y + tank.nodes.y * at.z);
}

/// Shares of the three nodes around a place, along each side.
fn weights(off: vec3f) -> array<vec3f, 3> {
  let left = 1.5 - off;
  let middle = off - 1.0;
  let right = off - 0.5;
  return array<vec3f, 3>(0.5 * left * left, 0.75 - middle * middle, 0.5 * right * right);
}

@compute @workgroup_size(64)
fn empty(@builtin(global_invocation_id) id: vec3u) {
  if (id.x < arrayLength(&flow)) {
    for (var k = 0u; k < 4u; k++) {
      atomicStore(&shares[4u * id.x + k], 0);
    }
  }
}

@compute @workgroup_size(64)
fn scatter(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= arrayLength(&drops)) {
    return;
  }
  let drop = drops[id.x];
  let base = floor(drop.place - 0.5);
  let off = drop.place - base;
  let w = weights(off);
  // Water that is squeezed pushes back. It never pulls, so splashes can come off.
  let squeeze = clamp(drop.crowd / tank.full, 1.0, 1.6);
  let pressure = tank.sound * tank.full / 3.0 * (squeeze * squeeze * squeeze - 1.0);
  let shear = tank.thickness * drop.crowd * (drop.swirl + transpose(drop.swirl));
  let stress = shear - mat3x3f(pressure, 0, 0, 0, pressure, 0, 0, 0, pressure);
  let affine = drop.swirl - (4.0 * tank.time / max(drop.crowd, 0.2 * tank.full)) * stress;
  for (var k = 0u; k < 27u; k++) {
    let step = vec3u(k % 3u, (k / 3u) % 3u, k / 9u);
    let weight = w[step.x].x * w[step.y].y * w[step.z].z;
    let momentum = weight * (drop.speed + affine * (vec3f(step) - off));
    let at = 4u * node(vec3u(base) + step);
    let whole = vec4i(round(WHOLE * vec4f(momentum, weight)));
    atomicAdd(&shares[at], whole.x);
    atomicAdd(&shares[at + 1u], whole.y);
    atomicAdd(&shares[at + 2u], whole.z);
    atomicAdd(&shares[at + 3u], whole.w);
  }
}

/// The part of the reach of a node that is inside of a wall `gap` cells away.
fn inside(gap: f32) -> f32 {
  let d = clamp(gap, -1.4, 1.5);
  if (d > 0.5) {
    return 1.0 - (1.5 - d) * (1.5 - d) * (1.5 - d) / 6.0;
  }
  if (d < -0.5) {
    return (1.5 + d) * (1.5 + d) * (1.5 + d) / 6.0;
  }
  return 0.5 + 0.75 * d - d * d * d / 3.0;
}

@compute @workgroup_size(64)
fn move_nodes(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= arrayLength(&flow)) {
    return;
  }
  let sum = vec4f(vec4i(atomicLoad(&shares[4u * i]), atomicLoad(&shares[4u * i + 1u]), atomicLoad(&shares[4u * i + 2u]), atomicLoad(&shares[4u * i + 3u]))) / WHOLE;
  if (sum.w <= 0.0) {
    flow[i] = vec4f();
    return;
  }
  var speed = sum.xyz / sum.w + tank.time * tank.gravity;
  let at = vec3f(vec3u(i % tank.nodes.x, (i / tank.nodes.x) % tank.nodes.y, i / (tank.nodes.x * tank.nodes.y)));
  var low = at - tank.edge;
  let high = vec3f(tank.nodes) - 1.0 - tank.edge - at;
  low.x = at.x - tank.wall;
  speed = select(speed, max(speed, vec3f(tank.wall_speed, 0.0, 0.0)), low <= vec3f(0.0));
  speed = select(speed, min(speed, vec3f(0.0)), high <= vec3f(0.0));
  var room = inside(low.x) * inside(low.y) * inside(low.z) * inside(high.x) * inside(high.y) * inside(high.z);
  if (tank.pillar.z > 0.0) {
    let out = at.xz - tank.pillar.xy;
    let gap = length(out) - tank.pillar.z;
    let normal = out / max(length(out), 1e-3);
    let into = dot(speed.xz, normal);
    if (gap <= 0.0 && into < 0.0) {
      speed = vec3f(speed.x - into * normal.x, speed.y, speed.z - into * normal.y);
    }
    room *= inside(gap);
  }
  speed *= min(1.0, tank.fastest / max(length(speed), 1e-6));
  // Next to a wall, half of the reach is empty. Without this, the water would gather there.
  flow[i] = vec4f(speed, sum.w / max(room, 0.02));
}

@compute @workgroup_size(64)
fn collect(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= arrayLength(&drops)) {
    return;
  }
  var place = drops[id.x].place;
  let base = floor(place - 0.5);
  let off = place - base;
  let w = weights(off);
  var sum = vec4f();
  var swirl = mat3x3f();
  for (var k = 0u; k < 27u; k++) {
    let step = vec3u(k % 3u, (k / 3u) % 3u, k / 9u);
    let share = w[step.x].x * w[step.y].y * w[step.z].z * flow[node(vec3u(base) + step)];
    let arm = 4.0 * (vec3f(step) - off);
    sum += share;
    swirl += mat3x3f(share.xyz * arm.x, share.xyz * arm.y, share.xyz * arm.z);
  }
  var speed = sum.xyz;
  place += tank.time * speed;
  if (tank.pillar.z > 0.0) {
    let out = place.xz - tank.pillar.xy;
    let far = max(length(out), 1e-3);
    if (far < tank.pillar.z) {
      let edge = tank.pillar.xy + out * (tank.pillar.z / far);
      place = vec3f(edge.x, place.y, edge.y);
    }
  }
  let low = vec3f(tank.wall, tank.edge, tank.edge);
  let high = vec3f(tank.nodes) - 1.0 - tank.edge;
  drops[id.x].place = clamp(place, low, high);
  drops[id.x].speed = speed;
  drops[id.x].swirl = swirl;
  // The nodes know the crowd of a moment ago. Since then, the flow has squeezed or stretched it.
  drops[id.x].crowd = sum.w / clamp(1.0 + tank.time * (swirl[0].x + swirl[1].y + swirl[2].z), 0.8, 1.25);
}

/// Now and then, neighbors in the water become neighbors in the memory, too.
@compute @workgroup_size(64)
fn find_cell(@builtin(global_invocation_id) id: vec3u) {
  if (id.x < arrayLength(&drops)) {
    cells[id.x] = node(vec3u(floor(drops[id.x].place)));
  }
}

@compute @workgroup_size(64)
fn sort_drops(@builtin(global_invocation_id) id: vec3u) {
  if (id.x < arrayLength(&drops)) {
    sorted[id.x] = drops[order[id.x]];
  }
}
