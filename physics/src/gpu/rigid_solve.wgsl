// Pushes the bodies apart, color by color. Inside of a color, no two workers change the same body.

@group(0) @binding(0) var<uniform> world: World;
@group(0) @binding(1) var<storage, read_write> bodies: array<Body>;
@group(0) @binding(2) var<storage, read> shapes: array<vec4f>;
@group(0) @binding(3) var<storage, read_write> contacts: array<Contact>;
@group(0) @binding(4) var<storage, read> firsts: array<u32>;
@group(0) @binding(5) var<storage, read> turns: array<u32>;
@group(1) @binding(0) var<uniform> color: u32;

@compute @workgroup_size(64)
fn fall(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= arrayLength(&bodies) || bodies[i].lightness == 0.0) {
    return;
  }
  let speed = bodies[i].speed + world.time * world.gravity;
  bodies[i].speed = speed * min(1.0, world.fastest / max(length(speed), 1e-6));
  bodies[i].spin /= 1.0 + world.time * world.drag;
}

@compute @workgroup_size(64)
fn travel(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= arrayLength(&bodies)) {
    return;
  }
  bodies[i].place += world.time * bodies[i].speed;
  let q = bodies[i].turn;
  let spin = 0.5 * world.time * bodies[i].spin;
  bodies[i].turn = normalize(q + vec4f(q.w * spin + cross(spin, q.xyz), -dot(spin, q.xyz)));
}

/// How much a twist changes the spin of a body.
fn twisted(body: Body, shape: vec4f, twist: vec3f) -> vec3f {
  if (is_ball(shape)) {
    return 2.5 * body.lightness / (shape.x * shape.x) * twist;
  }
  let s = shape.xyz * shape.xyz;
  let ease = 3.0 * body.lightness / vec3f(s.y + s.z, s.z + s.x, s.x + s.y);
  return rotate(body.turn, ease * unrotate(body.turn, twist));
}

fn hit(body: ptr<function, Body>, shape: vec4f, arm: vec3f, push: vec3f) {
  if ((*body).lightness > 0.0) {
    (*body).speed += (*body).lightness * push;
    (*body).spin += twisted(*body, shape, cross(arm, push));
  }
}

fn speed_at(body: Body, arm: vec3f) -> vec3f {
  return body.speed + cross(body.spin, arm);
}

fn arm_of(body: Body, shape: vec4f, own: vec3f) -> vec3f {
  return select(rotate(body.turn, own), own, is_ball(shape));
}

/// Speed along a direction that one unit of push gives.
fn answer(body: Body, shape: vec4f, arm: vec3f, way: vec3f) -> f32 {
  if (body.lightness == 0.0) {
    return 0.0;
  }
  let lever = cross(arm, way);
  return body.lightness + dot(lever, twisted(body, shape, lever));
}

const REPEAT = 0u;  // starts with the pushes of the last step
const PRESS = 1u;   // stops the bodies and moves them out of each other
const CALM = 2u;    // takes away the speed that came from moving them out

fn solve(worker: u32, work: u32) {
  let place = firsts[color] + worker;
  if (place >= firsts[color + 1u]) {
    return;
  }
  let k = turns[place];
  let ia = contacts[k].a;
  let ib = contacts[k].b;
  let normal = contacts[k].normal;
  let shape_a = shapes[ia];
  let shape_b = shapes[ib];
  var a = bodies[ia];
  var b = bodies[ib];
  let soft = select(world.soft, world.hard, a.lightness * b.lightness == 0.0);
  let side = normalize(select(vec3f(0.0, normal.z, -normal.y), vec3f(normal.y, -normal.x, 0.0), abs(normal.z) < 0.7));
  let other = cross(normal, side);
  for (var i = 0u; i < contacts[k].count; i++) {
    let point = contacts[k].points[i];
    var arm_a = arm_of(a, shape_a, point.on_a);
    var arm_b = arm_of(b, shape_b, point.on_b);
    let way = b.place + arm_b - a.place - arm_a;
    let gap = dot(way, normal);
    // Both bodies get the push at the same place, or it would turn the pair.
    arm_a += 0.5 * way;
    arm_b -= 0.5 * way;
    if (work == REPEAT) {
      let push = point.push * normal + point.rub;
      hit(&a, shape_a, arm_a, -push);
      hit(&b, shape_b, arm_b, push);
      continue;
    }

    let slide = speed_at(b, arm_b) - speed_at(a, arm_a);
    var rub = point.rub;
    rub -= side * dot(slide, side) / (answer(a, shape_a, arm_a, side) + answer(b, shape_b, arm_b, side));
    rub -= other * dot(slide, other) / (answer(a, shape_a, arm_a, other) + answer(b, shape_b, arm_b, other));
    rub *= min(1.0, world.friction * point.push / max(length(rub), 1e-9));
    hit(&a, shape_a, arm_a, point.rub - rub);
    hit(&b, shape_b, arm_b, rub - point.rub);

    let closing = dot(speed_at(b, arm_b) - speed_at(a, arm_a), normal);
    let mass = 1.0 / (answer(a, shape_a, arm_a, normal) + answer(b, shape_b, arm_b, normal));
    var push = point.push;
    if (gap > 0.0) {
      push -= mass * (closing + gap / world.time);
    } else if (work == PRESS) {
      push -= mass * soft.y * (closing + max(soft.x * gap, -world.out)) + soft.z * push;
    } else {
      push -= mass * closing;
    }
    push = max(push, 0.0);
    hit(&a, shape_a, arm_a, (point.push - push) * normal);
    hit(&b, shape_b, arm_b, (push - point.push) * normal);
    contacts[k].points[i].push = push;
    contacts[k].points[i].rub = rub;
  }
  if (a.lightness > 0.0) {
    bodies[ia].speed = a.speed;
    bodies[ia].spin = a.spin;
  }
  if (b.lightness > 0.0) {
    bodies[ib].speed = b.speed;
    bodies[ib].spin = b.spin;
  }
}

@compute @workgroup_size(64)
fn repeat_pushes(@builtin(global_invocation_id) id: vec3u) {
  solve(id.x, REPEAT);
}

@compute @workgroup_size(64)
fn press(@builtin(global_invocation_id) id: vec3u) {
  solve(id.x, PRESS);
}

@compute @workgroup_size(64)
fn calm(@builtin(global_invocation_id) id: vec3u) {
  solve(id.x, CALM);
}
