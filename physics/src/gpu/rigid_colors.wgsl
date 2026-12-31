// Gives every contact a color, so that contacts of one color never share a body.

@group(0) @binding(0) var<storage, read> bodies: array<Body>;
@group(0) @binding(1) var<storage, read_write> contacts: array<Contact>;
@group(0) @binding(2) var<storage, read_write> taken: array<atomic<u32>>;   // colors around each body, one bit for each
@group(0) @binding(3) var<storage, read_write> claims: array<atomic<u32>>;  // best offer for each body
@group(0) @binding(4) var<storage, read_write> firsts: array<atomic<u32>>;  // first place of each color in `turns`
@group(0) @binding(5) var<storage, read_write> turns: array<u32>;           // contacts sorted by color
@group(0) @binding(6) var<storage, read_write> found: array<atomic<u32>>;
@group(0) @binding(7) var<storage, read_write> calls: array<u32>;           // how many groups of workers to start
@group(1) @binding(0) var<uniform> round: u32;

@compute @workgroup_size(64)
fn reset(@builtin(global_invocation_id) id: vec3u) {
  if (id.x < arrayLength(&taken)) {
    atomicStore(&taken[id.x], 0u);
    atomicStore(&claims[id.x], NONE);
  }
  if (id.x < arrayLength(&firsts)) {
    atomicStore(&firsts[id.x], 0u);
  }
  if (id.x < arrayLength(&found)) {
    atomicStore(&found[id.x], 0u);
  }
}

fn start(call: u32, workers: u32) {
  calls[3u * call] = (workers + 63u) / 64u;
  calls[3u * call + 1u] = 1u;
  calls[3u * call + 2u] = 1u;
}

@compute @workgroup_size(1)
fn call_pairs() {
  start(0u, atomicLoad(&found[PAIRS]));
}

@compute @workgroup_size(1)
fn call_contacts() {
  start(1u, min(atomicLoad(&found[CONTACTS]), arrayLength(&contacts)));
}

fn moves(body: u32) -> bool {
  return bodies[body].lightness > 0.0;
}

fn exists(contact: u32) -> bool {
  return contact < min(atomicLoad(&found[CONTACTS]), arrayLength(&contacts));
}

fn take(contact: u32) {
  let bit = 1u << contacts[contact].color;
  atomicOr(&taken[contacts[contact].a], bit);
  atomicOr(&taken[contacts[contact].b], bit);
}

/// Contacts of the step before keep their color.
@compute @workgroup_size(64)
fn keep(@builtin(global_invocation_id) id: vec3u) {
  if (exists(id.x) && contacts[id.x].color != NONE) {
    take(id.x);
  }
}

/// Later rounds have better offers, so nobody has to clear the old ones. No two offers of a round are equal.
fn offer(contact: u32) -> u32 {
  return ((255u - round) << 24u) | ((contact * 2654435761u) & 0xffffffu);
}

@compute @workgroup_size(64)
fn bid(@builtin(global_invocation_id) id: vec3u) {
  if (!exists(id.x) || contacts[id.x].color != NONE) {
    return;
  }
  let own = offer(id.x);
  if (moves(contacts[id.x].a)) {
    atomicMin(&claims[contacts[id.x].a], own);
  }
  if (moves(contacts[id.x].b)) {
    atomicMin(&claims[contacts[id.x].b], own);
  }
}

/// Whoever won both of its bodies takes the first color that is free at both.
@compute @workgroup_size(64)
fn settle(@builtin(global_invocation_id) id: vec3u) {
  if (!exists(id.x) || contacts[id.x].color != NONE) {
    return;
  }
  let own = offer(id.x);
  let a = contacts[id.x].a;
  let b = contacts[id.x].b;
  if ((moves(a) && atomicLoad(&claims[a]) != own) || (moves(b) && atomicLoad(&claims[b]) != own)) {
    return;
  }
  // The colors around a fixed thing do not matter, because nobody moves it.
  let free = ~(select(0u, atomicLoad(&taken[a]), moves(a)) | select(0u, atomicLoad(&taken[b]), moves(b)));
  if (free != 0u) {
    contacts[id.x].color = firstTrailingBit(free);
    take(id.x);
  }
}

// The contacts are sorted by color in the same way as the bodies by cell.
@compute @workgroup_size(64)
fn count_colors(@builtin(global_invocation_id) id: vec3u) {
  if (!exists(id.x)) {
    return;
  }
  if (contacts[id.x].color == NONE) {
    atomicAdd(&found[WAITING], 1u);
    return;
  }
  atomicAdd(&firsts[contacts[id.x].color + 1u], 1u);
}

@compute @workgroup_size(1)
fn sum_colors() {
  var sum = 0u;
  for (var i = 1u; i <= COLORS; i++) {
    let count = atomicLoad(&firsts[i]);
    atomicStore(&firsts[i], sum);
    sum += count;
    if (count > 0u) {
      atomicStore(&found[USED], i);
    }
  }
}

@compute @workgroup_size(64)
fn sort_colors(@builtin(global_invocation_id) id: vec3u) {
  if (exists(id.x) && contacts[id.x].color != NONE) {
    turns[atomicAdd(&firsts[contacts[id.x].color + 1u], 1u)] = id.x;
  }
}
