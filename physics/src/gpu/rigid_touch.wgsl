// Where do two shapes touch? Balls have one point, and boxes up to four.

/// What two bodies share, before it is a `Contact`.
struct Touch {
  normal: vec3f,  // from a to b
  count: u32,
  on_a: array<vec3f, 4>,
  on_b: array<vec3f, 4>,
}

/// Bodies that are this far apart will touch before the next search.
var<private> margin: f32;

fn one_point(normal: vec3f, on_a: vec3f, on_b: vec3f) -> Touch {
  var touch: Touch;
  touch.normal = normal;
  touch.on_a[0] = on_a;
  touch.on_b[0] = on_b;
  touch.count = select(0u, 1u, dot(on_b - on_a, normal) < margin);
  return touch;
}

fn swapped(touch: Touch) -> Touch {
  return Touch(-touch.normal, touch.count, touch.on_b, touch.on_a);
}

fn ball_ball(a: Body, b: Body, radius_a: f32, radius_b: f32) -> Touch {
  let way = b.place - a.place;
  let far = length(way);
  let normal = select(vec3f(0, 1, 0), way / far, far > 1e-6);
  return one_point(normal, a.place + normal * radius_a, b.place - normal * radius_b);
}

fn box_ball(box: Body, half: vec3f, ball: Body, radius: f32) -> Touch {
  let at = unrotate(box.turn, ball.place - box.place);
  var near = clamp(at, -half, half);
  var normal = at - near;
  let far = length(normal);
  if (far > 1e-6) {
    normal /= far;
  } else {
    // The middle of the ball is inside: leave through the closest side.
    let room = half - abs(at);
    var k = 0u;
    if (room.y < room[k]) { k = 1u; }
    if (room.z < room[k]) { k = 2u; }
    let way = select(-1.0, 1.0, at[k] >= 0.0);
    normal[k] = way;
    near[k] = way * half[k];
  }
  let out = rotate(box.turn, normal);
  return one_point(out, box.place + rotate(box.turn, near), ball.place - out * radius);
}

/// Closest points of an edge of each box.
fn edge_edge(a: Body, half_a: vec3f, m: mat3x3f, i: u32, b: Body, half_b: vec3f, n: mat3x3f, j: u32, normal: vec3f) -> Touch {
  var corner_a = sign(normal * m) * half_a;
  var corner_b = -sign(normal * n) * half_b;
  corner_a[i] = 0.0;
  corner_b[j] = 0.0;
  let p = a.place + m * corner_a;
  let q = b.place + n * corner_b;
  let along = dot(m[i], n[j]);
  let scale = 1.0 / max(1.0 - along * along, 1e-6);
  let on_i = dot(q - p, m[i]);
  let on_j = dot(q - p, n[j]);
  let s = clamp((on_i - along * on_j) * scale, -half_a[i], half_a[i]);
  let t = clamp((along * on_i - on_j) * scale, -half_b[j], half_b[j]);
  return one_point(normal, p + m[i] * s, q + n[j] * t);
}

/// Four of up to eight points: the deepest one, and three that make the patch wide.
fn widest(points: array<vec3f, 8>, count: u32, side: u32, up: f32) -> array<vec3f, 8> {
  var all = points;
  var best: array<vec3f, 8>;
  var axis = vec3f();
  axis[side] = 1.0;
  for (var pick = 0u; pick < 4u; pick++) {
    var top = pick;
    var most = -1e9;
    for (var i = pick; i < count; i++) {
      let p = all[i];
      // At nearly the same depth, always prefer the same end. Otherwise the points jump.
      var score = -up * p[side] + 0.02 * (p[(side + 1u) % 3u] + 0.7 * p[(side + 2u) % 3u]);
      if (pick == 1u) {
        score = distance(p, best[0]);
      } else if (pick > 1u) {
        let area = dot(cross(best[1] - best[0], p - best[0]), axis);
        score = select(-area, area, pick == 2u);
      }
      if (score > most) {
        most = score;
        top = i;
      }
    }
    best[pick] = all[top];
    all[top] = all[pick];
  }
  return best;
}

/// Cuts the facing side of `other` to the size of the side of `box`. What is left touches it.
fn face_face(box: Body, half: vec3f, m: mat3x3f, side: u32, normal: vec3f, other: Body, half_other: vec3f, n: mat3x3f) -> Touch {
  let facing = normal * n;
  var k = 0u;
  if (abs(facing.y) > abs(facing[k])) { k = 1u; }
  if (abs(facing.z) > abs(facing[k])) { k = 2u; }
  let i1 = (k + 1u) % 3u;
  let i2 = (k + 2u) % 3u;
  let middle = (other.place - n[k] * sign(facing[k]) * half_other[k] - box.place) * m;
  let across = (n[i1] * half_other[i1]) * m;
  let along = (n[i2] * half_other[i2]) * m;
  var shape: array<vec3f, 8>;
  shape[0] = middle - across - along;
  shape[1] = middle + across - along;
  shape[2] = middle + across + along;
  shape[3] = middle - across + along;
  var count = 4u;
  for (var edge = 0u; edge < 4u; edge++) {
    let axis = (side + 1u + edge / 2u) % 3u;
    let way = f32(edge % 2u) * 2.0 - 1.0;
    var whole = shape;
    let corners = count;
    count = 0u;
    for (var i = 0u; i < corners; i++) {
      let p = whole[i];
      let q = whole[(i + 1u) % corners];
      let room_p = half[axis] - way * p[axis];
      let room_q = half[axis] - way * q[axis];
      if (room_p >= 0.0 && count < 8u) {
        shape[count] = p;
        count++;
      }
      if (room_p * room_q < 0.0 && count < 8u) {
        shape[count] = p + (q - p) * (room_p / (room_p - room_q));
        count++;
      }
    }
  }
  let up = select(-1.0, 1.0, dot(normal, m[side]) > 0.0);
  var touch: Touch;
  touch.normal = normal;
  var kept: array<vec3f, 8>;
  var close = 0u;
  for (var i = 0u; i < count; i++) {
    if (up * shape[i][side] - half[side] < margin) {
      kept[close] = shape[i];
      close++;
    }
  }
  if (close > 4u) {
    kept = widest(kept, close, side, up);
  }
  touch.count = min(close, 4u);
  for (var i = 0u; i < touch.count; i++) {
    var on_box = kept[i];
    on_box[side] = up * half[side];
    touch.on_a[i] = box.place + m * on_box;
    touch.on_b[i] = box.place + m * kept[i];
  }
  return touch;
}

/// Two boxes are apart if a plane fits between them. Of the 15 directions that such a plane can have,
/// the one with the least overlap tells how they touch.
fn box_box(a: Body, half_a: vec3f, b: Body, half_b: vec3f) -> Touch {
  let m = axes(a.turn);
  let n = axes(b.turn);
  let way = b.place - a.place;
  let r = transpose(m) * n;
  let t = way * m;
  let u = way * n;
  let wide = mat3x3f(abs(r[0]), abs(r[1]), abs(r[2]));
  var gap_a = abs(t) - half_a - wide * half_b;
  var gap_b = abs(u) - half_b - half_a * wide;
  var most = gap_a.x;
  var side = 0u;
  for (var i = 1u; i < 6u; i++) {
    let gap = select(gap_b[i % 3u], gap_a[i % 3u], i < 3u);
    // Another side has to be clearly better, or the contact jumps between two equal ones.
    if (gap > most + 1e-3) {
      most = gap;
      side = i;
    }
  }
  var edge = 9u;
  var line = vec3f();
  for (var k = 0u; k < 9u; k++) {
    let axis = cross(m[k / 3u], n[k % 3u]);
    let size = length(axis);
    if (size < 1e-2) {
      continue;
    }
    let reach = dot(abs(axis * m), half_a) + dot(abs(axis * n), half_b);
    let gap = (abs(dot(way, axis)) - reach) / size;
    if (gap > most + 2e-3) {
      most = gap;
      edge = k;
      line = axis / size;
    }
  }
  if (most > margin) {
    return Touch();
  }
  if (edge < 9u) {
    let normal = select(-line, line, dot(line, way) > 0.0);
    return edge_edge(a, half_a, m, edge / 3u, b, half_b, n, edge % 3u, normal);
  }
  if (side < 3u) {
    return face_face(a, half_a, m, side, m[side] * select(-1.0, 1.0, t[side] > 0.0), b, half_b, n);
  }
  side -= 3u;
  return swapped(face_face(b, half_b, n, side, n[side] * select(1.0, -1.0, u[side] > 0.0), a, half_a, m));
}

fn touch_of(a: Body, shape_a: vec4f, b: Body, shape_b: vec4f) -> Touch {
  margin = world.margin + world.step * distance(a.speed, b.speed);
  if (is_ball(shape_a) && is_ball(shape_b)) {
    return ball_ball(a, b, shape_a.x, shape_b.x);
  }
  if (is_ball(shape_a)) {
    return swapped(box_ball(b, shape_b.xyz, a, shape_a.x));
  }
  if (is_ball(shape_b)) {
    return box_ball(a, shape_a.xyz, b, shape_b.x);
  }
  return box_box(a, shape_a.xyz, b, shape_b.xyz);
}
