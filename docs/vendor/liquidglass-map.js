// src/map-encode.ts
var NEUTRAL_BYTE = 128;
var NEUTRAL = 0.5019607843137255;
var clamp1 = (x) => x < -1 ? -1 : x > 1 ? 1 : x;
function encodeOffset(dir) {
  return Math.round((0.5 + 0.5 * clamp1(dir)) * 255);
}
function encodeSpec(r) {
  return Math.round(127 * clamp1(r) + 128);
}
function specMaskValues(tint = [1, 1, 1]) {
  return `0 0 0 0 ${tint[0]}  0 0 0 0 ${tint[1]}  0 0 0 0 ${tint[2]}  0 0 1 0 -${NEUTRAL}`;
}
function darkMaskValues() {
  return `0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  0 0 -1 0 ${NEUTRAL}`;
}

// src/displacement.ts
function erf(x) {
  return Math.tanh(1.7724538509 * x);
}
function domeIntegral(R, half) {
  let sum = 0;
  for (let k = 0; k <= 200; k++) {
    const p = k / 200 * half;
    const s = p / Math.sqrt(R * R - p * p);
    sum += k === 0 || k === 200 ? 0.5 * s : s;
  }
  return sum / 200;
}
function computeDomeConstants(domeDepth, halfW, halfH) {
  const a = Math.max(0.01, Math.min(domeDepth, Math.min(halfW, halfH) - 1));
  const Rx = (halfW * halfW + a * a) / (2 * a);
  const Ry = (halfH * halfH + a * a) / (2 * a);
  const lx = domeIntegral(Rx, halfW);
  const ly = domeIntegral(Ry, halfH);
  return { Rx, Ry, scaleX: lx > 0 ? 0.5 / lx : 1, scaleY: ly > 0 ? 0.5 / ly : 1 };
}
function domeGradient(pos, R, scale) {
  const n = Math.min(pos, 0.999 * R);
  return n / Math.sqrt(R * R - n * n) * scale;
}
function renderDisplacementMap(o) {
  const { radius, depth } = o;
  const profile = o.profile ?? "erf";
  const dome = o.dome ?? 0;
  const edge = o.edge ?? 0;
  const glow = o.glow ?? 0;
  const shade = o.shade ?? 0;
  const margin = o.margin ?? 0;
  const cw = o.width + 2 * margin;
  const chh = o.height + 2 * margin;
  const cv = document.createElement("canvas");
  cv.width = cw;
  cv.height = chh;
  const ctx = cv.getContext("2d", { willReadFrequently: true });
  if (!ctx) return cv;
  const img = ctx.createImageData(cw, chh);
  const halfW = o.width / 2;
  const halfH = o.height / 2;
  const S = Math.min(radius, Math.min(halfW, halfH));
  const iw = Math.max(0, halfW - depth);
  const ih = Math.max(0, halfH - depth);
  const v = Math.max(0, Math.min(radius, Math.min(iw, ih)));
  const E = depth > 0 ? 1 / (depth * Math.SQRT2) : 1e6;
  const F = dome > 0 ? computeDomeConstants(dome, halfW, halfH) : null;
  const specOn = edge > 0 || glow > 0;
  const rot = (o.specularRotation ?? 45) * Math.PI / 180;
  const ck = Math.cos(rot);
  const sk = Math.sin(rot);
  const glowSpread = 1;
  const glowExp = 1.5;
  const GI = (1 - glowSpread) * Math.SQRT2;
  const GT = glowSpread * Math.SQRT2;
  const edgeW = 3 * (o.pxScale ?? 1);
  const edgeExp = 1.5;
  const writePixel = (tr, tc, inside, dist, i, umag, mmag) => {
    const t = (tr * cw + tc) * 4;
    if (inside) {
      const x = tc + 0.5 - cw / 2;
      const y = tr + 0.5 - chh / 2;
      const u = F ? Math.sign(x) * umag : Math.max(-1, Math.min(1, x / halfW));
      const m = F ? Math.sign(y) * mmag : Math.max(-1, Math.min(1, y / halfH));
      img.data[t] = encodeOffset(-u * i);
      img.data[t + 1] = encodeOffset(-m * i);
      if (specOn || shade > 0) {
        const linSigned = Math.max(-1, Math.min(1, x / halfW)) * ck + Math.max(-1, Math.min(1, y / halfH)) * sk;
        const lin = Math.abs(linSigned);
        let r = 0;
        if (glow > 0)
          r += glow * Math.pow(GT > 1e-3 ? Math.min(1, Math.max(0, lin - GI) / GT) : 0, glowExp) * i;
        const band = Math.max(0, 1 + dist / edgeW);
        const shadow = Math.max(0, -linSigned);
        if (edge > 0) {
          r += edge * band * Math.pow(Math.max(0, linSigned), edgeExp);
          r += edge * band * (1 - shade) * Math.pow(shadow, edgeExp);
        }
        if (shade > 0) r -= shade * band * Math.pow(shadow, edgeExp);
        img.data[t + 2] = encodeSpec(r);
      } else {
        img.data[t + 2] = NEUTRAL_BYTE;
      }
    } else {
      img.data[t] = NEUTRAL_BYTE;
      img.data[t + 1] = NEUTRAL_BYTE;
      img.data[t + 2] = NEUTRAL_BYTE;
    }
    img.data[t + 3] = 255;
  };
  const halfRows = Math.ceil(chh / 2);
  const halfCols = Math.ceil(cw / 2);
  for (let row = 0; row < halfRows; row++) {
    const mrow = chh - 1 - row;
    for (let col = 0; col < halfCols; col++) {
      const mcol = cw - 1 - col;
      const gx = Math.abs(col + 0.5 - cw / 2);
      const gy = Math.abs(row + 0.5 - chh / 2);
      const M = gx - halfW + S;
      const C = gy - halfH + S;
      const Lx = Math.max(M, 0);
      const Hy = Math.max(C, 0);
      const dist = Math.sqrt(Lx * Lx + Hy * Hy) + Math.min(Math.max(M, C), 0) - S;
      const inside = dist < 0;
      let i = 0;
      let umag = 0;
      let mmag = 0;
      if (inside) {
        if (F) {
          umag = domeGradient(gx, F.Rx, F.scaleX);
          mmag = domeGradient(gy, F.Ry, F.scaleY);
        }
        if (profile === "circle") {
          const t = depth > 0 ? Math.max(0, 1 + dist / depth) : 0;
          i = 1 - Math.sqrt(1 - t * t);
        } else {
          const ex = gx - iw + v;
          const ey = gy - ih + v;
          const d2 = Math.sqrt(Math.max(ex, 0) ** 2 + Math.max(ey, 0) ** 2) + Math.min(Math.max(ex, ey), 0) - v;
          i = 0.5 * (1 + erf(d2 * E));
        }
      }
      writePixel(row, col, inside, dist, i, umag, mmag);
      if (mcol !== col) writePixel(row, mcol, inside, dist, i, umag, mmag);
      if (mrow !== row) writePixel(mrow, col, inside, dist, i, umag, mmag);
      if (mcol !== col && mrow !== row) writePixel(mrow, mcol, inside, dist, i, umag, mmag);
    }
  }
  ctx.putImageData(img, 0, 0);
  return cv;
}
var mapCache = /* @__PURE__ */ new Map();
var MAP_CACHE_MAX = 24;
function buildDisplacementMap(o) {
  const key = [
    o.width,
    o.height,
    o.radius,
    o.depth,
    o.profile ?? "erf",
    o.dome ?? 0,
    o.edge ?? 0,
    o.glow ?? 0,
    o.shade ?? 0,
    o.margin ?? 0,
    o.specularRotation ?? 45,
    o.pxScale ?? 1
  ].join("|");
  const hit = mapCache.get(key);
  if (hit) {
    mapCache.delete(key);
    mapCache.set(key, hit);
    return hit;
  }
  const url = renderDisplacementMap(o).toDataURL();
  mapCache.set(key, url);
  if (mapCache.size > MAP_CACHE_MAX) {
    const oldest = mapCache.keys().next().value;
    if (oldest != null) mapCache.delete(oldest);
  }
  return url;
}

export { NEUTRAL, buildDisplacementMap, computeDomeConstants, darkMaskValues, encodeOffset, encodeSpec, erf, renderDisplacementMap, specMaskValues };
