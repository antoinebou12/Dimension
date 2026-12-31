// The arms and the methods of the pages about inverse kinematics that compare methods.

import { vectors } from "./math.js";

export const METHODS = [["fabrik", "FABRIK"], ["fabrik-sqp", "FABRIK + SQP"], ["ccd", "CCD"], ["jacobian", "Jacobian"], ["halley", "Halley"], ["hessian", "Hessian"]];
export const nameOf = (method) => METHODS.find(([id]) => id === method)[1];

/** The distance that counts as reached, in meters. */
export const NEAR = 1e-3;

// Each joint: shift from the joint before, axis, first angle, and how far it can turn with limits.
const ROBOT = [
  [[0, 0, 0], [0, 1, 0], 0.4, 2.6],
  [[0, 0.7, 0], [0, 0, 1], 1.0, 1.9],
  [[1.4, 0, 0], [0, 0, 1], -1.1, 2.3],
  [[0.6, 0, 0], [1, 0, 0], 0.3, 2.6],
  [[0.6, 0, 0], [0, 0, 1], -0.6, 1.7],
  [[0.45, 0, 0], [1, 0, 0], 0, 2.6],
];
const FLAT = [0.35, 0.25, 0.2, 0.2, 0.15, 0].map((angle, i) => [[i ? 0.8 : 0, 0, 0], [0, 1, 0], angle, i ? 1.1 : 2.6]);
const SNAKE = Array.from({ length: 11 }, (_, i) => [[0, i ? 0.38 : 0, 0], i % 2 ? [0, 0, 1] : i ? [1, 0, 0] : [0, 1, 0], i ? [0.22, -0.12, 0.16][i % 3] : 0, i ? 0.9 : 2.6]);

const same = (p) => p;

/**
 * `path` is the middle and the half size of the way that the target goes. The hinges of the flat arm
 * turn around y in WebAssembly, so `show` puts it upright, and `world` leads back.
 */
export const ARMS = {
  robot: {
    name: "Robot, five hinges", joints: ROBOT, flat: false, path: [[1.5, 1.5, 0.35], [0.55, 0.75, 0.9]], show: same, world: same,
    view: { flat: false, fit: [2.1, 1.65], target: [0.75, 1.2, 0] }, size: 0.12,
  },
  flat: {
    name: "Flat, five hinges", joints: FLAT, flat: true, path: [[1.5, 1.5, 0], [0.85, 0.75, 0]], show: ([x, y, z]) => [x, -z, y], world: ([x, y, z]) => [x, z, -y],
    view: { flat: true, fit: [3.2, 2.5], target: [1.1, 1.1, 0] }, size: 0.11,
  },
  snake: {
    name: "Tentacle, eleven hinges", joints: SNAKE, flat: false, path: [[1.3, 2.1, 0.3], [0.7, 0.8, 1]], show: same, world: same,
    view: { flat: false, fit: [2.4, 1.95], target: [0.6, 1.75, 0] }, size: 0.09,
  },
};

/** Builds an arm. Its tip is the last node. */
export function build(WasmArmature, { joints }, limited) {
  const arm = new WasmArmature(1, 1);
  joints.forEach(([[x, y, z], [a, b, c], angle], i) => i && arm.addRevoluteJoint(i - 1, i, x, y, z, a, b, c, angle));
  if (limited) joints.forEach((joint, i) => i < joints.length - 1 && arm.setAngleLimits(i, -joint[3], joint[3]));
  arm.unpack(joints.map((joint) => joint[2]));
  return arm;
}

/** Bones and joints of a follower for `drawArm`. */
export function partsOf(follower, { show }) {
  const flat = vectors(follower.hinges());
  const places = flat.filter((_, i) => i % 2 === 0).map(show);
  const axes = flat.filter((_, i) => i % 2 === 1).map(show);
  return {
    places,
    bones: places.slice(1).map((p, i) => [places[i], p]),
    joints: places.slice(0, -1).map((at, i) => ({ at, axis: axes[i] })),
  };
}
