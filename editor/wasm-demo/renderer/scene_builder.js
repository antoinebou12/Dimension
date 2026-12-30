// Shared scene geometry packer for WebGPU and WebGL2 backends.
// Produces flat interleaved vertex arrays (tri: pos3+norm3+col3, line: pos3+col3)
// plus screen-space picking targets.

import {
  UNIT_CUBE_MESH,
  SPHERE_MESH,
  LOW_SPHERE_MESH,
  CYL_MESH,
  cross,
  normalize,
  rotateQuat,
  hexToRgb,
} from "./math3d.js";

function pushMesh(triVerts, edgeVerts, mesh, pos, q, scale, rgb, addEdges) {
  const world = mesh.verts.map((v) => {
    const r = rotateQuat(q, [v[0] * scale[0], v[1] * scale[1], v[2] * scale[2]]);
    return [pos[0] + r[0], pos[1] + r[1], pos[2] + r[2]];
  });
  for (const face of mesh.faces) {
    if (face.length < 3) continue;
    const p0 = world[face[0]];
    const p1 = world[face[1]];
    const p2 = world[face[2]];
    if (!p0 || !p1 || !p2) continue;
    const n = normalize(cross(
      [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]],
      [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]],
    ));
    for (let t = 1; t < face.length - 1; t++) {
      const a = world[face[0]];
      const b = world[face[t]];
      const c = world[face[t + 1]];
      triVerts.push(
        a[0], a[1], a[2], n[0], n[1], n[2], rgb[0], rgb[1], rgb[2],
        b[0], b[1], b[2], n[0], n[1], n[2], rgb[0], rgb[1], rgb[2],
        c[0], c[1], c[2], n[0], n[1], n[2], rgb[0], rgb[1], rgb[2],
      );
    }
    if (addEdges) {
      const edgeCol = addEdges;
      for (let k = 0; k < face.length; k++) {
        const va = world[face[k]];
        const vb = world[face[(k + 1) % face.length]];
        edgeVerts.push(
          va[0], va[1], va[2], edgeCol[0], edgeCol[1], edgeCol[2],
          vb[0], vb[1], vb[2], edgeCol[0], edgeCol[1], edgeCol[2],
        );
      }
    }
  }
}

export function extractPointLights(extra) {
  const lights = (extra.nodes || []).filter((n) => n.visible && n.kind?.type === "light").slice(0, 4);
  const posArr = new Float32Array(16);
  const colArr = new Float32Array(16);
  const col3Arr = new Float32Array(12);
  lights.forEach((l, i) => {
    posArr[i * 4] = l.position[0];
    posArr[i * 4 + 1] = l.position[1];
    posArr[i * 4 + 2] = l.position[2];
    posArr[i * 4 + 3] = l.kind.range || 16.0;
    const rgb = hexToRgb(l.color, [1, 0.96, 0.88]);
    const inten = l.kind.intensity || 1.2;
    colArr[i * 4] = rgb[0] * inten;
    colArr[i * 4 + 1] = rgb[1] * inten;
    colArr[i * 4 + 2] = rgb[2] * inten;
    colArr[i * 4 + 3] = 0;
    col3Arr[i * 3] = rgb[0] * inten;
    col3Arr[i * 3 + 1] = rgb[1] * inten;
    col3Arr[i * 3 + 2] = rgb[2] * inten;
  });
  return { count: lights.length, posArr, colArr, col3Arr };
}

export function buildSceneGeometry({ getMesh, projectPoint, width, height, bodyState, renderCfg, selectedId, extra, vp, dark }) {
  const algo = renderCfg.algorithm || "shaded";
  const showTets = Boolean(renderCfg.show_tets || algo === "tet-wireframe");
  const floorVerts = [];
  const gridLines = [];
  const solidVerts = [];
  const softVerts = [];
  const wireVerts = [];
  const tetVerts = [];
  const pickItems = [];
  const stride = 19;

  const floorSize = 22;
  const fc = dark ? [0.13, 0.17, 0.25] : [0.87, 0.91, 0.96];
  floorVerts.push(
    -floorSize, -0.004, -floorSize, 0, 1, 0, fc[0], fc[1], fc[2],
    -floorSize, -0.004, floorSize, 0, 1, 0, fc[0], fc[1], fc[2],
    floorSize, -0.004, floorSize, 0, 1, 0, fc[0], fc[1], fc[2],
    -floorSize, -0.004, -floorSize, 0, 1, 0, fc[0], fc[1], fc[2],
    floorSize, -0.004, floorSize, 0, 1, 0, fc[0], fc[1], fc[2],
    floorSize, -0.004, -floorSize, 0, 1, 0, fc[0], fc[1], fc[2],
  );

  if (renderCfg.show_grid !== false) {
    const gc = dark ? [0.24, 0.31, 0.44] : [0.7, 0.77, 0.86];
    const major = dark ? [0.39, 0.47, 0.65] : [0.54, 0.62, 0.75];
    for (let g = -10; g <= 10; g++) {
      const col = g === 0 ? major : gc;
      gridLines.push(g, 0.003, -10, col[0], col[1], col[2], g, 0.003, 10, col[0], col[1], col[2]);
      gridLines.push(-10, 0.003, g, col[0], col[1], col[2], 10, 0.003, g, col[0], col[1], col[2]);
    }
  }

  for (let i = 0; i + stride - 1 < bodyState.length; i += stride) {
    const id = bodyState[i];
    const kind = bodyState[i + 1];
    if (kind === 0) continue;
    const pos = [bodyState[i + 2], bodyState[i + 3], bodyState[i + 4]];
    const q = [bodyState[i + 5], bodyState[i + 6], bodyState[i + 7], bodyState[i + 8]];
    const a = bodyState[i + 9];
    const b = bodyState[i + 10];
    const c = bodyState[i + 11];
    const baseRgb = [bodyState[i + 12], bodyState[i + 13], bodyState[i + 14]];
    const sleeping = bodyState[i + 15] > 0.5;

    const sp = projectPoint(pos, vp);
    if (sp) {
      const boundR = kind === 1 ? Math.hypot(a, b, c) : kind === 2 ? a : Math.max(a + b, 0.55);
      const radPx = (boundR * Math.min(width, height) * 0.9) / Math.max(0.5, sp.w);
      pickItems.push({ id, x: sp.x, y: sp.y, z: sp.w, r: Math.max(14, radPx) });
    }

    const isSel = id === selectedId;
    const rgb = algo === "contacts" ? (sleeping ? [0.46, 0.56, 0.72] : [0.96, 0.45, 0.36]) : baseRgb;
    // Outline crisp box edges when selected so curved/voxel meshes stay uncluttered.
    const edgeCol = algo === "wireframe" ? rgb : (isSel && kind === 1 ? [0.98, 0.62, 0.14] : null);

    let mesh;
    let scale = [1, 1, 1];
    if (kind === 1) { mesh = UNIT_CUBE_MESH; scale = [a, b, c]; }
    else if (kind === 2) { mesh = SPHERE_MESH; scale = [a, a, a]; }
    else if (kind === 3) { mesh = CYL_MESH; scale = [a, 2 * (a + b), a]; }
    else if (kind === 4) { mesh = CYL_MESH; scale = [a, b, a]; }
    else { mesh = getMesh(id); }
    pushMesh(solidVerts, wireVerts, mesh, pos, q, scale, rgb, edgeCol);
  }

  const water = extra.waterParticles || [];
  for (let i = 0; i + 3 < water.length; i += 4) {
    const p = [water[i], water[i + 1], water[i + 2]];
    const r = water[i + 3];
    pushMesh(solidVerts, wireVerts, LOW_SPHERE_MESH, p, [1, 0, 0, 0], [r, r, r], [0.16, 0.68, 0.97], null);
  }

  const soft = extra.softSurfaces || [];
  for (let i = 0; i + 11 < soft.length; i += 12) {
    const p0 = [soft[i], soft[i + 1], soft[i + 2]];
    const p1 = [soft[i + 3], soft[i + 4], soft[i + 5]];
    const p2 = [soft[i + 6], soft[i + 7], soft[i + 8]];
    const rgb = [soft[i + 9], soft[i + 10], soft[i + 11]];
    const n = normalize(cross(
      [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]],
      [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]],
    ));
    softVerts.push(
      p0[0], p0[1], p0[2], n[0], n[1], n[2], rgb[0], rgb[1], rgb[2],
      p1[0], p1[1], p1[2], n[0], n[1], n[2], rgb[0], rgb[1], rgb[2],
      p2[0], p2[1], p2[2], n[0], n[1], n[2], rgb[0], rgb[1], rgb[2],
    );
    if (algo === "wireframe") {
      wireVerts.push(
        p0[0], p0[1], p0[2], rgb[0], rgb[1], rgb[2], p1[0], p1[1], p1[2], rgb[0], rgb[1], rgb[2],
        p1[0], p1[1], p1[2], rgb[0], rgb[1], rgb[2], p2[0], p2[1], p2[2], rgb[0], rgb[1], rgb[2],
        p2[0], p2[1], p2[2], rgb[0], rgb[1], rgb[2], p0[0], p0[1], p0[2], rgb[0], rgb[1], rgb[2],
      );
    }
  }

  if (showTets && extra.tetEdges?.length) {
    const te = extra.tetEdges;
    const tc = dark ? [0.99, 0.85, 0.36] : [0.08, 0.2, 0.42];
    for (let i = 0; i + 5 < te.length; i += 6) {
      tetVerts.push(
        te[i], te[i + 1], te[i + 2], tc[0], tc[1], tc[2],
        te[i + 3], te[i + 4], te[i + 5], tc[0], tc[1], tc[2],
      );
    }
  }

  return { floorVerts, gridLines, solidVerts, softVerts, wireVerts, tetVerts, pickItems };
}
