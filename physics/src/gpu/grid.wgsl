// Sorts things by the cell they are in: count, sum up, hand out places. Every step is parallel.
//
// Afterwards, the things of cell c are order[starts[c]] up to order[starts[c + 1] - 1].

/// Part of `starts` that one round of the sum works on.
struct Part {
  first: u32,
  count: u32,
  above: u32,  // where the sums of the blocks go
}

@group(0) @binding(0) var<storage, read> cells: array<u32>;  // cell of each thing
@group(0) @binding(1) var<storage, read_write> starts: array<atomic<u32>>;  // two more than cells, then the sums of blocks
@group(0) @binding(2) var<storage, read_write> order: array<u32>;
@group(1) @binding(0) var<uniform> part: Part;

const BLOCK = 256u;
var<workgroup> block: array<u32, BLOCK>;

@compute @workgroup_size(64)
fn clear(@builtin(global_invocation_id) id: vec3u) {
  if (id.x < arrayLength(&starts)) {
    atomicStore(&starts[id.x], 0u);
  }
}

// One place further than the cell, so that handing out places moves each start back to its own cell.
@compute @workgroup_size(64)
fn count(@builtin(global_invocation_id) id: vec3u) {
  if (id.x < arrayLength(&cells)) {
    atomicAdd(&starts[cells[id.x] + 1u], 1u);
  }
}

/// Every number of a block becomes the sum of those before it. The whole sum goes one level up.
@compute @workgroup_size(BLOCK)
fn sum_block(@builtin(local_invocation_index) i: u32, @builtin(workgroup_id) group: vec3u) {
  let at = group.x * BLOCK + i;
  var own = 0u;
  if (at < part.count) {
    own = atomicLoad(&starts[part.first + at]);
  }
  block[i] = own;
  for (var reach = 1u; reach < BLOCK; reach *= 2u) {
    workgroupBarrier();
    let before = select(0u, block[i - reach], i >= reach);
    workgroupBarrier();
    block[i] += before;
  }
  workgroupBarrier();
  if (at < part.count) {
    atomicStore(&starts[part.first + at], block[i] - own);
  }
  if (i == BLOCK - 1u) {
    atomicStore(&starts[part.above + group.x], block[i]);
  }
}

/// Adds what the blocks before have.
@compute @workgroup_size(64)
fn add_above(@builtin(global_invocation_id) id: vec3u) {
  if (id.x < part.count) {
    atomicAdd(&starts[part.first + id.x], atomicLoad(&starts[part.above + id.x / BLOCK]));
  }
}

@compute @workgroup_size(64)
fn hand_out(@builtin(global_invocation_id) id: vec3u) {
  if (id.x < arrayLength(&cells)) {
    order[atomicAdd(&starts[cells[id.x] + 1u], 1u)] = id.x;
  }
}
