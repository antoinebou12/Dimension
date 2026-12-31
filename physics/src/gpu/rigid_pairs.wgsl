// Broad phase: which bodies are close enough to look at them in detail?

@group(0) @binding(0) var<uniform> world: World;
@group(0) @binding(1) var<storage, read> bodies: array<Body>;
@group(0) @binding(2) var<storage, read> shapes: array<vec4f>;
@group(0) @binding(3) var<storage, read_write> cells: array<u32>;
@group(0) @binding(4) var<storage, read_write> reach: array<vec4f>;  // half sides of the box around a body and its way
@group(0) @binding(5) var<storage, read> starts: array<u32>;
@group(0) @binding(6) var<storage, read> order: array<u32>;
@group(0) @binding(7) var<storage, read_write> pairs: array<vec2u>;
@group(0) @binding(8) var<storage, read_write> found: array<atomic<u32>>;

fn cell_of(place: vec3f) -> vec3i {
  return vec3i(floor(place / world.cell));
}

/// The world has no edge, so far cells may share a bucket.
fn bucket(cell: vec3i) -> u32 {
  let c = vec3u(cell);
  return ((c.x * 73856093u) ^ (c.y * 19349663u) ^ (c.z * 83492791u)) & (world.buckets - 1u);
}

@compute @workgroup_size(64)
fn enter(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= arrayLength(&bodies)) {
    return;
  }
  cells[i] = bucket(cell_of(bodies[i].place));
  var half = shapes[i].xxx;
  if (!is_ball(shapes[i])) {
    let m = axes(bodies[i].turn);
    half = abs(m[0]) * shapes[i].x + abs(m[1]) * shapes[i].y + abs(m[2]) * shapes[i].z;
  }
  // Whoever could get here before the next search counts, too.
  reach[i] = vec4f(half + 0.5 * world.margin + abs(bodies[i].speed) * world.step, 0.0);
}

fn look(a: u32, b: u32) {
  let gap = abs(bodies[a].place - bodies[b].place) - reach[a].xyz - reach[b].xyz;
  if (any(gap > vec3f()) || bodies[a].lightness + bodies[b].lightness == 0.0) {
    return;
  }
  let slot = atomicAdd(&found[PAIRS], 1u);
  if (slot < arrayLength(&pairs)) {
    pairs[slot] = vec2u(a, b);
  }
}

@compute @workgroup_size(64)
fn find_pairs(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= arrayLength(&bodies)) {
    return;
  }
  for (var b = 0u; b < min(world.big, i); b++) {
    look(b, i);
  }
  if (i < world.big) {
    return;
  }
  let own = cell_of(bodies[i].place);
  for (var k = 0; k < 27; k++) {
    let cell = own + vec3i(k % 3, (k / 3) % 3, k / 9) - 1;
    let c = bucket(cell);
    for (var s = starts[c]; s < starts[c + 1u]; s++) {
      let other = order[s];
      // Every pair once, and no bodies of another cell with the same bucket.
      if (other > i && all(cell_of(bodies[other].place) == cell)) {
        look(i, other);
      }
    }
  }
}
