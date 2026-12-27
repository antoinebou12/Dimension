// A person of rods with round ends, for `JointScene`. Rods have a shape, so the parts can feel each other.

import { sub } from "./math.js";

/** Adds all bodies and joints, `high` above the floor. Returns the numbers of the parts. */
export function ragdoll(scene, high = 0) {
  const { lab } = scene;
  const at = (x, y, z = 0) => [x, y + high, z];
  /** A joint that is not in the middle of its range: `middle` is where the cone looks. */
  const ball = (a, b, point, middle, way, cone, twist) =>
    lab.connectSides(a, b, "shoulder", [...point, ...point], [...middle, ...way], [-twist, twist, cone]);

  const chest = scene.rod([at(-0.09, 1.22), at(0.09, 1.22)], 0.13, 12);
  const hips = scene.rod([at(-0.07, 0.95), at(0.07, 0.95)], 0.12, 10);
  const head = scene.ball(at(0, 1.52), 0.12, 4);
  ball(chest, hips, at(0, 1.08), [0, -1, 0], [0, -1, 0], 0.5, 0.4);
  ball(chest, head, at(0, 1.38), [0, 1, 0], [0, 1, 0], 0.5, 0.7);
  const hands = [];
  const feet = [];
  for (const side of [-1, 1]) {
    const [shoulder, elbow, wrist] = [at(0.28 * side, 1.27), at(0.32 * side, 1.0), at(0.33 * side, 0.75)];
    const [arm, hand] = [scene.rod([shoulder, elbow], 0.05, 2.5, "s3"), scene.rod([elbow, wrist], 0.042, 1.5, "s3")];
    ball(chest, arm, shoulder, [side, -0.5, 0.4], sub(elbow, shoulder), 1.4, 1);
    lab.connect(arm, hand, "hinge", elbow, [1, 0, 0], [-2.4, 0]);
    const [hip, knee, ankle] = [at(0.1 * side, 0.86), at(0.11 * side, 0.49), at(0.11 * side, 0.1)];
    const [thigh, shin] = [scene.rod([hip, knee], 0.07, 6, "s3"), scene.rod([knee, ankle], 0.055, 4, "s3")];
    ball(hips, thigh, hip, [0, -1, 0.4], sub(knee, hip), 1.1, 0.4);
    lab.connect(thigh, shin, "hinge", knee, [1, 0, 0], [0, 2.4]);
    hands.push(hand);
    feet.push(shin);
  }
  return { chest, hips, head, hands, feet, joints: 10 };
}
