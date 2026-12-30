// 2D orthographic scene renderer and 3D HUD/gizmo overlay canvas for Dimension Studio.
// Draws axes, springs, velocity vectors, placeable lights & cameras, URDF robot paths,
// contact clusters, simulation islands, 2D drag tethers, and the Cut laser.

import { cross, normalize } from "./math3d.js";

function drawGizmosAndOverlays(ctx, projectPoint, renderCfg, selectedId, extra, vp, dark) {
  const nodes = extra.nodes || [];
  for (const node of nodes) {
    if (!node.visible) continue;
    if (node.kind?.type === "light" && renderCfg.show_lights !== false) {
      const sp = projectPoint(node.position, vp);
      if (!sp) continue;
      const isSel = node.id === selectedId;
      ctx.save();
      ctx.strokeStyle = isSel ? "#f59e0b" : "#facc15";
      ctx.fillStyle = node.color || "#fde047";
      ctx.lineWidth = isSel ? 2.4 : 1.6;
      ctx.beginPath();
      ctx.arc(sp.x, sp.y, 7, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
      for (let k = 0; k < 8; k++) {
        const a = (k * Math.PI) / 4;
        ctx.beginPath();
        ctx.moveTo(sp.x + Math.cos(a) * 10, sp.y + Math.sin(a) * 10);
        ctx.lineTo(sp.x + Math.cos(a) * 15, sp.y + Math.sin(a) * 15);
        ctx.stroke();
      }
      ctx.font = "700 10px ui-sans-serif, system-ui, sans-serif";
      ctx.fillStyle = dark ? "#fef08a" : "#854d0e";
      ctx.fillText(node.name, sp.x + 12, sp.y - 8);
      ctx.restore();
    } else if (node.kind?.type === "camera" && renderCfg.show_cameras !== false) {
      const sp = projectPoint(node.position, vp);
      const tp = projectPoint(node.kind.target || [0, 1, 0], vp);
      if (!sp) continue;
      ctx.save();
      if (tp) {
        ctx.strokeStyle = "rgba(34, 211, 238, 0.45)";
        ctx.setLineDash([4, 4]);
        ctx.beginPath();
        ctx.moveTo(sp.x, sp.y);
        ctx.lineTo(tp.x, tp.y);
        ctx.stroke();
        ctx.setLineDash([]);
      }
      ctx.fillStyle = node.id === selectedId ? "#f59e0b" : "#06b6d4";
      ctx.strokeStyle = "#fff";
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.roundRect(sp.x - 8, sp.y - 6, 16, 12, 3);
      ctx.fill();
      ctx.stroke();
      ctx.font = "700 10px ui-sans-serif, system-ui, sans-serif";
      ctx.fillStyle = dark ? "#67e8f9" : "#0e7490";
      ctx.fillText("CAM", sp.x + 11, sp.y + 3);
      ctx.restore();
    }
  }

  const rpath = extra.robotPath || [];
  if (rpath.length >= 3) {
    ctx.save();
    ctx.strokeStyle = "#10b981";
    ctx.lineWidth = 2.2;
    ctx.setLineDash([6, 4]);
    ctx.beginPath();
    let started = false;
    for (let i = 0; i + 2 < rpath.length; i += 3) {
      const sp = projectPoint([rpath[i], rpath[i + 1], rpath[i + 2]], vp);
      if (!sp) continue;
      if (!started) { ctx.moveTo(sp.x, sp.y); started = true; }
      else ctx.lineTo(sp.x, sp.y);
    }
    if (rpath.length >= 6) {
      const first = projectPoint([rpath[0], rpath[1], rpath[2]], vp);
      if (first) ctx.lineTo(first.x, first.y);
    }
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.font = "700 10px ui-monospace, monospace";
    for (let i = 0; i + 2 < rpath.length; i += 3) {
      const sp = projectPoint([rpath[i], rpath[i + 1], rpath[i + 2]], vp);
      if (!sp) continue;
      ctx.fillStyle = "#10b981";
      ctx.beginPath();
      ctx.arc(sp.x, sp.y, 4.5, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = dark ? "#a7f3d0" : "#065f46";
      ctx.fillText(String(i / 3 + 1), sp.x + 6, sp.y - 5);
    }
    ctx.restore();
  }

  const dbg = extra.debugOverlays;
  if (dbg && renderCfg.show_contact_clusters && dbg.clusters?.length) {
    for (const patch of dbg.clusters) {
      const c = patch.centroid;
      const n = patch.normal;
      const u = patch.tangent_u;
      const v = patch.tangent_v;
      const hu = Math.max(0.08, patch.extents[0]);
      const hv = Math.max(0.08, patch.extents[1]);
      const corners = [
        [c[0] + u[0] * hu + v[0] * hv, c[1] + u[1] * hu + v[1] * hv, c[2] + u[2] * hu + v[2] * hv],
        [c[0] - u[0] * hu + v[0] * hv, c[1] - u[1] * hu + v[1] * hv, c[2] - u[2] * hu + v[2] * hv],
        [c[0] - u[0] * hu - v[0] * hv, c[1] - u[1] * hu - v[1] * hv, c[2] - u[2] * hu - v[2] * hv],
        [c[0] + u[0] * hu - v[0] * hv, c[1] + u[1] * hu - v[1] * hv, c[2] + u[2] * hu - v[2] * hv],
      ].map((p) => projectPoint(p, vp));
      if (corners.every(Boolean)) {
        ctx.fillStyle = "rgba(249, 115, 22, 0.25)";
        ctx.strokeStyle = "#f97316";
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.moveTo(corners[0].x, corners[0].y);
        for (let k = 1; k < 4; k++) ctx.lineTo(corners[k].x, corners[k].y);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
      }
      const cp = projectPoint(c, vp);
      const np = projectPoint([c[0] + n[0] * 0.4, c[1] + n[1] * 0.4, c[2] + n[2] * 0.4], vp);
      if (cp && np) {
        ctx.strokeStyle = "#ea580c";
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(cp.x, cp.y);
        ctx.lineTo(np.x, np.y);
        ctx.stroke();
      }
    }
  }

  if (dbg && renderCfg.show_islands && dbg.islands?.length) {
    ctx.font = "700 10px ui-sans-serif, system-ui, sans-serif";
    for (const isl of dbg.islands) {
      const lo = isl.aabb_min;
      const hi = isl.aabb_max;
      const pts = [
        [lo[0], lo[1], lo[2]], [hi[0], lo[1], lo[2]],
        [hi[0], hi[1], lo[2]], [lo[0], hi[1], lo[2]],
        [lo[0], lo[1], hi[2]], [hi[0], lo[1], hi[2]],
        [hi[0], hi[1], hi[2]], [lo[0], hi[1], hi[2]],
      ].map((p) => projectPoint(p, vp)).filter(Boolean);
      if (pts.length < 2) continue;
      let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
      for (const p of pts) {
        x0 = Math.min(x0, p.x); y0 = Math.min(y0, p.y);
        x1 = Math.max(x1, p.x); y1 = Math.max(y1, p.y);
      }
      ctx.save();
      ctx.strokeStyle = isl.color;
      ctx.lineWidth = 1.8;
      ctx.setLineDash([5, 4]);
      ctx.strokeRect(x0 - 4, y0 - 4, x1 - x0 + 8, y1 - y0 + 8);
      ctx.setLineDash([]);
      ctx.fillStyle = isl.color;
      ctx.fillText(`Island ${isl.id} (${isl.count}${isl.sleeping ? " zzz" : ""})`, x0 - 2, y0 - 7);
      ctx.restore();
    }
  }

  const drag = extra.dragSegment || [];
  if (drag.length === 6) {
    const a = projectPoint([drag[0], drag[1], drag[2]], vp);
    const b = projectPoint([drag[3], drag[4], drag[5]], vp);
    if (a && b) {
      ctx.strokeStyle = "#06b6d4";
      ctx.lineWidth = 2.6;
      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
      ctx.stroke();
      ctx.fillStyle = "#22d3ee";
      ctx.beginPath();
      ctx.arc(a.x, a.y, 4.5, 0, Math.PI * 2);
      ctx.arc(b.x, b.y, 5.5, 0, Math.PI * 2);
      ctx.fill();
    }
  }
}

export function drawOverlay3d({ ctx, width, height, projectPoint, lastPicked, cutLine, bodyState, renderCfg, selectedId, extra, vp, dark }) {
  ctx.clearRect(0, 0, width, height);

  if (renderCfg.show_axes !== false) {
    const origin = projectPoint([0, 0.015, 0], vp);
    if (origin) {
      const axes = [
        [[1.4, 0.015, 0], "#ef4444", "X"],
        [[0, 1.4, 0], "#22c55e", "Y"],
        [[0, 0.015, 1.4], "#3b82f6", "Z"],
      ];
      ctx.font = "700 10px ui-monospace, monospace";
      for (const [end, color, label] of axes) {
        const ep = projectPoint(end, vp);
        if (!ep) continue;
        ctx.strokeStyle = color;
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(origin.x, origin.y);
        ctx.lineTo(ep.x, ep.y);
        ctx.stroke();
        ctx.fillStyle = color;
        ctx.fillText(label, ep.x + 4, ep.y - 4);
      }
    }
  }

  const springs = extra.springs || [];
  for (let i = 0; i + 6 < springs.length; i += 7) {
    const pa = [springs[i], springs[i + 1], springs[i + 2]];
    const pb = [springs[i + 3], springs[i + 4], springs[i + 5]];
    const coils = 10;
    const dx = pb[0] - pa[0], dy = pb[1] - pa[1], dz = pb[2] - pa[2];
    const side = normalize(cross([dx, dy, dz], [0, 0, 1]));
    ctx.strokeStyle = dark ? "#34d399" : "#0f766e";
    ctx.lineWidth = 2.4;
    ctx.beginPath();
    for (let s = 0; s <= coils; s++) {
      const t = s / coils;
      const off = s === 0 || s === coils ? 0 : (s % 2 === 0 ? 0.14 : -0.14);
      const sp = projectPoint([pa[0] + dx * t + side[0] * off, pa[1] + dy * t + side[1] * off, pa[2] + dz * t + side[2] * off], vp);
      if (!sp) continue;
      if (s === 0) ctx.moveTo(sp.x, sp.y);
      else ctx.lineTo(sp.x, sp.y);
    }
    ctx.stroke();
  }

  if (renderCfg.show_velocities || renderCfg.algorithm === "contacts") {
    const stride = 19;
    ctx.strokeStyle = dark ? "#fb923c" : "#ea580c";
    ctx.lineWidth = 2;
    for (let i = 0; i + stride - 1 < bodyState.length; i += stride) {
      const vel = [bodyState[i + 16], bodyState[i + 17], bodyState[i + 18]];
      if (Math.hypot(vel[0], vel[1], vel[2]) < 0.15) continue;
      const p0 = [bodyState[i + 2], bodyState[i + 3], bodyState[i + 4]];
      const p1 = [p0[0] + vel[0] * 0.25, p0[1] + vel[1] * 0.25, p0[2] + vel[2] * 0.25];
      const s0 = projectPoint(p0, vp);
      const s1 = projectPoint(p1, vp);
      if (!s0 || !s1) continue;
      ctx.beginPath();
      ctx.moveTo(s0.x, s0.y);
      ctx.lineTo(s1.x, s1.y);
      ctx.stroke();
    }
  }

  drawGizmosAndOverlays(ctx, projectPoint, renderCfg, selectedId, extra, vp, dark);

  const sel = lastPicked.find((item) => item.id === selectedId);
  if (sel) {
    ctx.strokeStyle = "rgba(245, 158, 11, 0.9)";
    ctx.lineWidth = 1.6;
    ctx.setLineDash([4, 4]);
    ctx.beginPath();
    ctx.arc(sel.x, sel.y, Math.min(80, Math.max(18, sel.r * 0.72)), 0, Math.PI * 2);
    ctx.stroke();
    ctx.setLineDash([]);
  }

  if (cutLine) {
    ctx.strokeStyle = "#f43f5e";
    ctx.lineWidth = 2.6;
    ctx.setLineDash([7, 5]);
    ctx.beginPath();
    ctx.moveTo(cutLine.x0, cutLine.y0);
    ctx.lineTo(cutLine.x1, cutLine.y1);
    ctx.stroke();
    ctx.setLineDash([]);
  }
}

export function renderScene2d({ ctx, width, height, ortho, projectPoint, getMesh, cutLine, bodyState, renderCfg, selectedId, extra, bgHex, clearGl, dark }) {
  clearGl?.();
  ctx.clearRect(0, 0, width, height);
  if (!clearGl) {
    ctx.fillStyle = bgHex;
    ctx.fillRect(0, 0, width, height);
  }

  if (renderCfg.show_grid !== false) {
    ctx.strokeStyle = dark ? "rgba(148,163,184,0.16)" : "rgba(71,85,105,0.16)";
    ctx.lineWidth = 1;
    for (let gx = -12; gx <= 12; gx++) {
      const a = projectPoint([gx, -6, 0], null);
      const b = projectPoint([gx, 10, 0], null);
      ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.stroke();
    }
    for (let gy = -4; gy <= 10; gy++) {
      const a = projectPoint([-12, gy, 0], null);
      const b = projectPoint([12, gy, 0], null);
      ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.stroke();
    }
    const glp = projectPoint([-12, 0, 0], null);
    const grp = projectPoint([12, 0, 0], null);
    ctx.strokeStyle = dark ? "#94a3b8" : "#334155";
    ctx.lineWidth = 2;
    ctx.beginPath(); ctx.moveTo(glp.x, glp.y); ctx.lineTo(grp.x, grp.y); ctx.stroke();
  }

  const pickItems = [];
  const stride = 19;
  for (let i = 0; i + stride - 1 < bodyState.length; i += stride) {
    const id = bodyState[i];
    const kind = bodyState[i + 1];
    if (kind === 0) continue;
    const pos = [bodyState[i + 2], bodyState[i + 3], bodyState[i + 4]];
    const q = [bodyState[i + 5], bodyState[i + 6], bodyState[i + 7], bodyState[i + 8]];
    const a = bodyState[i + 9];
    const b = bodyState[i + 10];
    const rgb = [bodyState[i + 12], bodyState[i + 13], bodyState[i + 14]];
    const fill = `rgb(${Math.round(rgb[0] * 255)},${Math.round(rgb[1] * 255)},${Math.round(rgb[2] * 255)})`;
    const sp = projectPoint(pos, null);
    pickItems.push({ id, x: sp.x, y: sp.y, z: 1, r: Math.max(12, a * ortho.zoom) });

    ctx.save();
    ctx.translate(sp.x, sp.y);
    const angle = Math.atan2(2 * (q[0] * q[3] + q[1] * q[2]), 1 - 2 * (q[2] * q[2] + q[3] * q[3]));
    ctx.rotate(-angle);
    ctx.fillStyle = fill;
    ctx.strokeStyle = id === selectedId ? "#f59e0b" : (dark ? "rgba(255,255,255,0.3)" : "rgba(15,23,42,0.28)");
    ctx.lineWidth = id === selectedId ? 2.6 : 1.2;
    if (kind === 2) {
      ctx.beginPath(); ctx.arc(0, 0, a * ortho.zoom, 0, Math.PI * 2); ctx.fill(); ctx.stroke();
    } else if (kind === 1) {
      const w = a * 2 * ortho.zoom, h = b * 2 * ortho.zoom;
      ctx.fillRect(-w * 0.5, -h * 0.5, w, h); ctx.strokeRect(-w * 0.5, -h * 0.5, w, h);
    } else if (kind === 3 || kind === 4) {
      const w = a * 2 * ortho.zoom, h = (kind === 3 ? 2 * (a + b) : b) * ortho.zoom;
      ctx.fillRect(-w * 0.5, -h * 0.5, w, h); ctx.strokeRect(-w * 0.5, -h * 0.5, w, h);
    } else {
      const mesh = getMesh(id);
      ctx.beginPath();
      for (const face of mesh.faces) {
        if (face.length < 3) continue;
        const v0 = mesh.verts[face[0]];
        ctx.moveTo(v0[0] * ortho.zoom, -v0[1] * ortho.zoom);
        for (let k = 1; k < face.length; k++) {
          const vk = mesh.verts[face[k]];
          ctx.lineTo(vk[0] * ortho.zoom, -vk[1] * ortho.zoom);
        }
        ctx.closePath();
      }
      ctx.fill(); ctx.stroke();
    }
    ctx.restore();
  }

  const water = extra.waterParticles || [];
  ctx.fillStyle = "rgba(56, 189, 248, 0.86)";
  for (let i = 0; i + 3 < water.length; i += 4) {
    const sp = projectPoint([water[i], water[i + 1], water[i + 2]], null);
    ctx.beginPath(); ctx.arc(sp.x, sp.y, Math.max(3, water[i + 3] * ortho.zoom), 0, Math.PI * 2); ctx.fill();
  }

  const soft = extra.softSurfaces || [];
  for (let i = 0; i + 11 < soft.length; i += 12) {
    const s0 = projectPoint([soft[i], soft[i + 1], soft[i + 2]], null);
    const s1 = projectPoint([soft[i + 3], soft[i + 4], soft[i + 5]], null);
    const s2 = projectPoint([soft[i + 6], soft[i + 7], soft[i + 8]], null);
    ctx.fillStyle = `rgb(${Math.round(soft[i + 9] * 255)},${Math.round(soft[i + 10] * 255)},${Math.round(soft[i + 11] * 255)})`;
    ctx.beginPath(); ctx.moveTo(s0.x, s0.y); ctx.lineTo(s1.x, s1.y); ctx.lineTo(s2.x, s2.y); ctx.closePath(); ctx.fill();
  }

  const springs = extra.springs || [];
  for (let i = 0; i + 6 < springs.length; i += 7) {
    const pa = [springs[i], springs[i + 1], 0];
    const pb = [springs[i + 3], springs[i + 4], 0];
    const coils = 10, dx = pb[0] - pa[0], dy = pb[1] - pa[1];
    const len = Math.hypot(dx, dy) || 1, nx = -dy / len, ny = dx / len;
    ctx.strokeStyle = dark ? "#34d399" : "#0f766e";
    ctx.lineWidth = 2.4;
    ctx.beginPath();
    for (let s = 0; s <= coils; s++) {
      const t = s / coils;
      const off = s === 0 || s === coils ? 0 : (s % 2 === 0 ? 0.14 : -0.14);
      const sp = projectPoint([pa[0] + dx * t + nx * off, pa[1] + dy * t + ny * off, 0], null);
      if (s === 0) ctx.moveTo(sp.x, sp.y);
      else ctx.lineTo(sp.x, sp.y);
    }
    ctx.stroke();
  }

  drawGizmosAndOverlays(ctx, projectPoint, renderCfg, selectedId, extra, null, dark);

  if (cutLine) {
    ctx.strokeStyle = "#f43f5e";
    ctx.lineWidth = 2.6;
    ctx.setLineDash([7, 5]);
    ctx.beginPath(); ctx.moveTo(cutLine.x0, cutLine.y0); ctx.lineTo(cutLine.x1, cutLine.y1); ctx.stroke();
    ctx.setLineDash([]);
  }
  return pickItems;
}
