// Narrow phase: looks at each pair in detail, and gives its points the pushes of the step before.

@group(0) @binding(0) var<uniform> world: World;
@group(0) @binding(1) var<storage, read> bodies: array<Body>;
@group(0) @binding(2) var<storage, read> shapes: array<vec4f>;
@group(0) @binding(3) var<storage, read> pairs: array<vec2u>;
@group(0) @binding(4) var<storage, read_write> contacts: array<Contact>;
@group(0) @binding(5) var<storage, read> before: array<Contact>;  // of the last step
@group(0) @binding(6) var<storage, read_write> table: array<atomic<u32>>;  // finds one of them
@group(0) @binding(7) var<storage, read_write> found: array<atomic<u32>>;

const TRIES = 32u;

fn own_place(body: Body, shape: vec4f, at: vec3f) -> vec3f {
  let arm = at - body.place;
  return select(unrotate(body.turn, arm), arm, is_ball(shape));
}

fn slot_of(a: u32, b: u32) -> u32 {
  return ((a * 2654435761u) ^ (b * 1597334677u)) >> 7u;
}

fn old_contact(a: u32, b: u32) -> u32 {
  for (var i = 0u; i < TRIES; i++) {
    let k = atomicLoad(&table[(slot_of(a, b) + i) % arrayLength(&table)]);
    if (k == NONE || (before[k].a == a && before[k].b == b)) {
      return k;
    }
  }
  return NONE;
}

@compute @workgroup_size(64)
fn find_contacts(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= min(atomicLoad(&found[PAIRS]), arrayLength(&pairs))) {
    return;
  }
  let pair = pairs[id.x];
  let a = bodies[pair.x];
  let b = bodies[pair.y];
  let shape_a = shapes[pair.x];
  let shape_b = shapes[pair.y];
  let touch = touch_of(a, shape_a, b, shape_b);
  if (touch.count == 0u) {
    return;
  }
  let slot = atomicAdd(&found[CONTACTS], 1u);
  if (slot >= arrayLength(&contacts)) {
    return;
  }
  var contact: Contact;
  contact.a = pair.x;
  contact.b = pair.y;
  contact.count = touch.count;
  contact.normal = touch.normal;
  contact.color = NONE;
  let old = old_contact(pair.x, pair.y);
  if (old != NONE) {
    contact.color = before[old].color;
  }
  let near = 0.3 * min(shape_a.x, shape_b.x);
  var used = 0u;
  var deepest = 0.0;
  for (var i = 0u; i < touch.count; i++) {
    deepest = max(deepest, dot(touch.on_a[i] - touch.on_b[i], touch.normal));
    var point: Point;
    point.on_a = own_place(a, shape_a, touch.on_a[i]);
    point.on_b = own_place(b, shape_b, touch.on_b[i]);
    // Warm start: the same corner needs about the same push as before.
    var same = NONE;
    var closest = near;
    for (var k = 0u; old != NONE && k < before[old].count; k++) {
      let apart = distance(before[old].points[k].on_b, point.on_b);
      if (apart < closest && (used & (1u << k)) == 0u) {
        closest = apart;
        same = k;
      }
    }
    if (same != NONE) {
      used |= 1u << same;
      let rub = before[old].points[same].rub;
      point.push = before[old].points[same].push;
      point.rub = rub - touch.normal * dot(rub, touch.normal);
    }
    contact.points[i] = point;
  }
  atomicMax(&found[DEPTH], u32(1e6 * deepest));
  contacts[slot] = contact;
}

@compute @workgroup_size(64)
fn forget(@builtin(global_invocation_id) id: vec3u) {
  if (id.x < arrayLength(&table)) {
    atomicStore(&table[id.x], NONE);
  }
}

/// Writes the contacts of this step into the table, for the next one.
@compute @workgroup_size(64)
fn remember(@builtin(global_invocation_id) id: vec3u) {
  let k = id.x;
  if (k >= min(atomicLoad(&found[CONTACTS]), arrayLength(&contacts))) {
    return;
  }
  let start = slot_of(contacts[k].a, contacts[k].b);
  for (var i = 0u; i < TRIES; i++) {
    let at = (start + i) % arrayLength(&table);
    loop {
      let result = atomicCompareExchangeWeak(&table[at], NONE, k);
      if (result.exchanged) {
        return;
      }
      if (result.old_value != NONE) {
        break;
      }
    }
  }
}
