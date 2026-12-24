/**
 * mathlib WASM demo — 3D math (raw API).
 */
import { initLib, byId, showError, needBuild } from "../shared.js";

try {
  const lib = await initLib();
  // Support both js_name (camelCase) and Rust symbol (snake_case) exports
  const mat3Det = lib.mat3Det ?? lib.mat3_det_wasm;
  const mat3Inverse = lib.mat3Inverse ?? lib.mat3_inverse_wasm;
  const mat3Mul = lib.mat3Mul ?? lib.mat3_mul_wasm;
  const mat3MulVec = lib.mat3MulVec ?? lib.mat3_mul_vec_wasm;
  const quatRotateVec = lib.quatRotateVec ?? lib.quat_rotate_vec_wasm;
  const quatToMat3 = lib.quatToMat3 ?? lib.quat_to_mat3_wasm;
  const vec3Dot = lib.vec3Dot ?? lib.vec3_dot_wasm;
  const vec3Cross = lib.vec3Cross ?? lib.vec3_cross_wasm;

  const lines = [];

  // Identity 3×3 (row-major)
  const id = [1, 0, 0, 0, 1, 0, 0, 0, 1];
  const detId = mat3Det(...id);
  lines.push(`det(I) = ${detId}`);

  // Diagonal matrix inverse
  const diag = [2, 0, 0, 0, 3, 0, 0, 0, 4];
  const inv = mat3Inverse(...diag);
  if (inv) {
    lines.push(`inv(diag(2,3,4))[0] = ${inv[0].toFixed(4)}, [4] = ${inv[4].toFixed(4)}`);
  }

  // Cross product (1,0,0) × (0,1,0) = (0,0,1)
  const cross = vec3Cross(1, 0, 0, 0, 1, 0);
  lines.push(`(1,0,0) × (0,1,0) = (${cross[0]}, ${cross[1]}, ${cross[2]})`);

  const dot = vec3Dot(1, 0, 0, 0, 1, 0);
  lines.push(`(1,0,0) · (0,1,0) = ${dot}`);

  // Quat identity rotate
  const rotated = quatRotateVec(1, 0, 0, 0, 1, 2, 3);
  lines.push(`quat(1,0,0,0) * (1,2,3) = (${rotated[0]}, ${rotated[1]}, ${rotated[2]})`);

  // Quat to 3×3
  const r = quatToMat3(1, 0, 0, 0);
  lines.push(`quatToMat3(identity): R[0]=${r[0].toFixed(2)}, R[4]=${r[4].toFixed(2)}, R[8]=${r[8].toFixed(2)}`);

  // M * v
  const mv = mat3MulVec(...id, 1, 2, 3);
  lines.push(`I * (1,2,3) = (${mv[0]}, ${mv[1]}, ${mv[2]})`);

  byId("out-math3d").textContent = lines.join("\n");
} catch (e) {
  if (e.message && e.message.includes("Failed to fetch")) {
    showError(needBuild);
  } else {
    showError(e.message || String(e));
  }
}
