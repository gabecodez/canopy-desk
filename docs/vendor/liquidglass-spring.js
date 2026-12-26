// src/dynamics.ts
function prefersReducedMotion() {
  return typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
}
function createSpring(initial, onUpdate, opts = {}) {
  const k = opts.stiffness ?? 400;
  const c = opts.damping ?? 26;
  const MAX_STEP = 0.02;
  let value = initial;
  let target = initial;
  let vel = 0;
  let raf = 0;
  let last = 0;
  const settled = () => Math.abs(value - target) < 1e-3 && Math.abs(vel) < 1e-3;
  const frame = (now) => {
    raf = 0;
    let dt = Math.min(0.1, (now - last) / 1e3);
    last = now;
    while (dt > 0) {
      const h = Math.min(dt, MAX_STEP);
      dt -= h;
      vel += (target - value) * k * h;
      vel *= Math.exp(-c * h);
      value += vel * h;
    }
    if (settled()) {
      value = target;
      vel = 0;
      onUpdate(value);
      return;
    }
    onUpdate(value);
    raf = requestAnimationFrame(frame);
  };
  const wake = () => {
    if (raf) return;
    last = performance.now();
    raf = requestAnimationFrame(frame);
  };
  const snap = (v) => {
    target = v;
    value = v;
    vel = 0;
    if (raf) cancelAnimationFrame(raf);
    raf = 0;
    onUpdate(v);
  };
  return {
    set(t) {
      if (t === target) return;
      if (prefersReducedMotion()) {
        snap(t);
        return;
      }
      target = t;
      wake();
    },
    snap,
    get: () => value,
    stop() {
      if (raf) cancelAnimationFrame(raf);
      raf = 0;
    }
  };
}
export { createSpring };
