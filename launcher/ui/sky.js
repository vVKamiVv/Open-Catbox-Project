// Background: night sky over the sea, a moon, and golden butterflies. Everything is drawn here, no images.
// Kept light for phones: what doesn't move is drawn once into a layer, each butterfly wing is a ready-made picture with
// its glow (a canvas blur every frame is what slows a phone down), and the sky draws at most 60 times a second.
(() => {
  "use strict";
  const canvas = document.getElementById("sky");
  const ctx = canvas.getContext("2d");
  const css = getComputedStyle(document.documentElement);
  const color = (name) => css.getPropertyValue(name).trim();
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  // a soft background doesn't need a phone's full sharpness, which can be three pixels to every one
  const MAX_DPR = /Android|iPhone|iPad/i.test(navigator.userAgent) ? 1.5 : 2;

  // one wing pair (right side) around the body at (512, 520), same drawing as the app icon
  const WING = new Path2D(
    "M520 470C560 330 700 200 850 210C930 216 900 330 840 400C790 460 660 500 530 500Z" +
    "M528 510C640 520 760 570 770 680C778 760 690 790 630 730C580 680 545 600 522 530Z");
  const HORIZON = 0.7;
  const MAX_SIZE = 0.075;
  const GLOW = 14; // canvas pixels
  const rand = (a, b) => a + Math.random() * (b - a);

  // the layers are made once and only resized: a new one per resize event piles up until collected (iOS caps the total)
  const bg = document.createElement("canvas"), wingPic = document.createElement("canvas");
  let w = 0, h = 0, dpr = 1, mx = 0, mr = 0, stars = [], flies = [], dust = [], wing = null;

  function resize() {
    dpr = Math.min(window.devicePixelRatio || 1, MAX_DPR);
    w = innerWidth; h = innerHeight;
    canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr);
    mx = w * 0.78; mr = Math.min(w, h) * 0.06;
    const my = h * 0.22;
    // stars hidden behind the moon would twinkle on its face
    stars = Array.from({ length: 170 }, () => ({
      x: Math.random() * w, y: Math.pow(Math.random(), 1.6) * h * HORIZON,
      r: rand(0.3, 1.3), phase: rand(0, 6.3), speed: rand(0.4, 1.6),
    })).filter((s) => Math.hypot(s.x - mx, s.y - my) > mr + s.r);
    if (!flies.length) flies = Array.from({ length: 11 }, () => spawn(true));
    drawBackground(my);
    wing = drawWing();
  }

  // resizing a canvas also clears it and resets its context
  function layer(c, width, height) {
    c.width = width; c.height = height;
    return c.getContext("2d");
  }

  // sky, moon and sea: everything but the twinkling, the moon's reflection and the butterflies
  function drawBackground(my) {
    const g = layer(bg, canvas.width, canvas.height);
    g.scale(dpr, dpr);
    const sky = g.createLinearGradient(0, 0, 0, h * HORIZON);
    sky.addColorStop(0, color("--night-0"));
    sky.addColorStop(0.65, color("--night-1"));
    sky.addColorStop(1, color("--night-2"));
    g.fillStyle = sky;
    g.fillRect(0, 0, w, h * HORIZON);

    // a faint crimson band where sky meets sea
    const band = g.createRadialGradient(w * 0.55, h * HORIZON, 0, w * 0.55, h * HORIZON, w * 0.7);
    band.addColorStop(0, "rgba(142, 27, 43, 0.38)");
    band.addColorStop(1, "rgba(142, 27, 43, 0)");
    g.fillStyle = band;
    g.fillRect(0, 0, w, h * HORIZON);

    const halo = g.createRadialGradient(mx, my, mr * 0.8, mx, my, mr * 5);
    halo.addColorStop(0, "rgba(247, 227, 166, 0.22)");
    halo.addColorStop(1, "rgba(247, 227, 166, 0)");
    g.fillStyle = halo;
    g.fillRect(mx - mr * 5, my - mr * 5, mr * 10, mr * 10);
    const moon = g.createRadialGradient(mx - mr * 0.3, my - mr * 0.3, mr * 0.1, mx, my, mr);
    moon.addColorStop(0, "#fffaf0");
    moon.addColorStop(1, "#e9d9ad");
    g.fillStyle = moon;
    g.beginPath(); g.arc(mx, my, mr, 0, 6.283); g.fill();

    const top = h * HORIZON;
    const sea = g.createLinearGradient(0, top, 0, h);
    sea.addColorStop(0, "#0d1638");
    sea.addColorStop(1, color("--night-0"));
    g.fillStyle = sea;
    g.fillRect(0, top, w, h - top);
    for (let y = top + 2; y < h; y += 5) {
      g.fillStyle = `rgba(120, 140, 200, ${0.05 * (1 - (y - top) / (h - top))})`;
      g.fillRect(0, y + 2, w, 1);
    }
  }

  // the right wing of the largest butterfly with its glow, its origin on the body; smaller ones scale it down
  function drawWing() {
    const scale = MAX_SIZE * dpr, pad = GLOW * 2;
    // the wing spans x 8..418 and y -320..270 around the body
    const ox = pad, oy = pad + 330 * scale;
    const c = wingPic, g = layer(c, Math.ceil(430 * scale) + pad * 2, Math.ceil(610 * scale) + pad * 2);
    g.translate(ox, oy);
    g.scale(scale, scale);
    g.translate(-512, -520);
    const fill = g.createLinearGradient(520, 200, 840, 780);
    fill.addColorStop(0, color("--gold-light"));
    fill.addColorStop(0.5, color("--gold"));
    fill.addColorStop(1, color("--gold-dark"));
    g.fillStyle = fill;
    g.shadowColor = "rgba(226, 182, 90, 0.8)";
    g.shadowBlur = GLOW;
    g.fill(WING);
    return { c, ox, oy, body: color("--gold-light") };
  }

  function spawn(anywhere) {
    return {
      x: anywhere ? rand(0, w) : rand(-40, w * 0.6),
      y: anywhere ? rand(h * 0.1, h * 0.95) : h + rand(20, 80),
      size: rand(0.035, MAX_SIZE), seed: rand(0, 100),
      flap: rand(0, 6.3), flapSpeed: rand(7, 11), drift: rand(14, 34),
    };
  }

  function drawFly(f) {
    const flap = 0.2 + 0.8 * Math.abs(Math.cos(f.flap));
    const k = f.size / (MAX_SIZE * dpr); // wing picture pixels to page pixels
    ctx.save();
    ctx.translate(f.x, f.y);
    ctx.rotate(Math.sin(f.seed + f.flap * 0.1) * 0.25);
    for (const side of [1, -1]) {
      ctx.save();
      ctx.scale(side * flap, 1);
      ctx.drawImage(wing.c, -wing.ox * k, -wing.oy * k, wing.c.width * k, wing.c.height * k);
      ctx.restore();
    }
    ctx.scale(f.size, f.size);
    ctx.fillStyle = wing.body;
    ctx.beginPath(); ctx.ellipse(0, 0, 15, 110, 0, 0, 6.283); ctx.fill();
    ctx.restore();
  }

  function step(dt, t) {
    for (let i = 0; i < flies.length; i++) {
      const f = flies[i];
      f.flap += dt * f.flapSpeed;
      f.x += (f.drift * 0.6 + Math.sin(t * 0.6 + f.seed) * 22) * dt;
      f.y += (-f.drift + Math.cos(t * 1.1 + f.seed) * 16) * dt;
      if (f.y < -60 || f.x > w + 60) flies[i] = spawn(false);
      if (Math.random() < dt * 3) dust.push({ x: f.x, y: f.y, life: 1, vx: rand(-6, 6), vy: rand(4, 14) });
    }
    dust = dust.filter((d) => (d.life -= dt * 0.5) > 0);
    for (const d of dust) { d.x += d.vx * dt; d.y += d.vy * dt; }
  }

  function draw(t) {
    if (!bg.width || !bg.height) return; // a minimised window has no size, and an empty layer can't be drawn
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.drawImage(bg, 0, 0);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    ctx.fillStyle = "rgb(247, 236, 210)";
    for (const s of stars) {
      ctx.globalAlpha = 0.35 + 0.65 * Math.abs(Math.sin(s.phase + t * s.speed));
      ctx.beginPath(); ctx.arc(s.x, s.y, s.r, 0, 6.283); ctx.fill();
    }

    // the moon's broken reflection on the sea
    const top = h * HORIZON;
    ctx.fillStyle = "rgb(247, 227, 166)";
    for (let y = top + 2, i = 0; y < h; y += 5, i++) {
      const depth = (y - top) / (h - top);
      const span = mr * (0.8 + depth * 2.6) * (0.6 + 0.4 * Math.sin(i * 1.7 + t * 1.3));
      const off = Math.sin(i * 0.9 + t * 0.8) * mr * 0.6 * depth;
      ctx.globalAlpha = 0.32 * (1 - depth * 0.7);
      ctx.fillRect(mx - span / 2 + off, y, span, 1.4);
    }

    for (const d of dust) {
      ctx.globalAlpha = d.life * 0.7;
      ctx.fillRect(d.x, d.y, 1.6, 1.6);
    }
    ctx.globalAlpha = 1;
    flies.forEach(drawFly);
  }

  // a sky drifting this slowly gains nothing past 60 frames a second, and phones' screens can ask for 120
  const FRAME = 1000 / 60;
  let last = performance.now(), drawn = 0;
  function frame(now) {
    requestAnimationFrame(frame);
    if (now - drawn < FRAME - 2) return;
    // keep to a 60 a second schedule rather than restart it from each frame, or 75 Hz would draw 37 and 144 Hz 48
    drawn = Math.min(now, Math.max(drawn + FRAME, now - FRAME));
    const dt = Math.min(0.05, (now - last) / 1000);
    last = now;
    step(dt, now / 1000);
    draw(now / 1000);
  }

  addEventListener("resize", () => { resize(); if (still) draw(0); });
  resize();
  if (still) draw(0); else requestAnimationFrame(frame);
})();
