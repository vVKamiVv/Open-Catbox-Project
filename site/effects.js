/* Short effects for every page: golden butterflies, the gameboard turning over, the red truth.
   Nothing here is needed to read or use the site. With motion reduced, or without this file, the pages stand as
   style.css leaves them. The pages call only Catbox.arrive(), for what they draw themselves. */
window.Catbox = (() => {
  "use strict";
  const root = document.documentElement;
  const $ = (sel, from = document) => from.querySelector(sel);
  const all = (sel, from = document) => [...from.querySelectorAll(sel)];

  /* ---------- Language menu ----------
     Native <details> works without script; this keeps the dropdown inside the viewport and closes it on outside clicks
     or Escape (including when reduced motion is enabled). */
  const menus = all(".lang-menu");
  if (menus.length) {
    const place = (menu) => {
      const list = $(".lang-list", menu);
      if (!list) return;
      list.style.left = "";
      list.style.right = "";
      list.style.transform = "";
      if (!menu.open) return;
      const pad = 12, vw = root.clientWidth;
      let r = list.getBoundingClientRect();
      if (r.left < pad) {
        list.style.right = "auto";
        list.style.left = "0";
        r = list.getBoundingClientRect();
      }
      if (r.right > vw - pad) {
        const shift = Math.max(pad - r.left, vw - pad - r.right);
        list.style.transform = `translateX(${Math.round(shift)}px)`;
      } else if (r.left < pad) {
        list.style.transform = `translateX(${Math.round(pad - r.left)}px)`;
      }
    };
    const close = (except = null) => menus.forEach((m) => { if (m !== except && m.open) m.open = false; });
    menus.forEach((menu) => menu.addEventListener("toggle", () => {
      if (menu.open) close(menu);
      place(menu);
    }));
    document.addEventListener("click", (e) => {
      if (!menus.some((m) => m.contains(e.target))) close();
    });
    document.addEventListener("keydown", (e) => {
      if (e.key !== "Escape") return;
      const open = menus.find((m) => m.open);
      if (!open) return;
      const focusInside = open.contains(document.activeElement);
      open.open = false;
      if (focusInside) $(".lang-trigger", open)?.focus();
    });
    addEventListener("resize", () => menus.forEach((m) => m.open && place(m)));
  }

  if (!root.classList.contains("motion")) return {};
  root.classList.add("fx");

  const between = (a, b) => a + Math.random() * (b - a);
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const on = () => !reduced.matches && !document.hidden;
  const wait = (ms) => new Promise((done) => setTimeout(done, ms));
  const at = (el, x = 0.5, y = 0.5) => {
    const r = el.getBoundingClientRect();
    return [r.left + r.width * x, r.top + r.height * y];
  };

  /* ---------- What the butterflies are drawn on ---------- */
  const canvas = document.createElement("canvas");
  canvas.className = "fx-layer";
  canvas.setAttribute("aria-hidden", "true");
  document.body.append(canvas);
  const g = canvas.getContext("2d");
  let w = 0, h = 0, list = [], last = 0, busy = false;
  const size = () => {
    const d = Math.min(2, devicePixelRatio || 1);
    w = canvas.clientWidth || innerWidth; // without the scrollbar
    h = innerHeight;
    canvas.width = w * d;
    canvas.height = h * d;
    g.setTransform(d, 0, 0, d, 0, 0);
  };
  size();
  addEventListener("resize", size);

  function tick(now) {
    const dt = Math.min(0.05, Math.max(0, (now - last) / 1000)), bits = list, ends = [];
    last = now;
    g.clearRect(0, 0, w, h);
    list = []; // what is drawn may add dust to it
    bits.forEach((b) => {
      if (b.wait > 0) { b.wait -= dt; list.push(b); return; }
      b.t += dt / b.life;
      if (b.t >= 1 || !on()) { if (b.end) ends.push(b.end); return; }
      list.push(b);
      b.draw(b);
    });
    g.globalAlpha = 1;
    ends.forEach((end) => end());
    busy = list.length > 0;
    if (busy) requestAnimationFrame(tick);
    else g.clearRect(0, 0, w, h);
  }
  function add(bit) {
    // what waits for a butterfly must not wait for ever
    if (list.length > 420) { if (bit.end) bit.end(); return; }
    list.push({ t: 0, wait: 0, ...bit });
    if (busy) return;
    busy = true;
    last = performance.now();
    requestAnimationFrame(tick);
  }

  /* One wing pair of the butterfly that marks the site's lists (style.css, --butterfly) */
  const WINGS = new Path2D("M0 0-10-7l2 8zM0 0-7 7l3-6z");
  const GOLDS = ["#d4af5f", "#f3d98f", "#ecd08a", "#d4af5f"];
  const dust = (x, y, c) => list.length < 300 && add({
    life: between(0.4, 0.9), x, y, r: between(0.6, 1.8), vy: between(10, 34),
    draw(b) { g.globalAlpha = (1 - b.t) * 0.8; g.fillStyle = c; g.beginPath(); g.arc(b.x, b.y + b.vy * b.t, b.r, 0, 7); g.fill(); },
  });
  /* It flutters from one place to another. It either lands there, or fades on the way out. */
  function fly([x0, y0], [x1, y1], { life = 1.3, late = 0, r = between(0.8, 1.7), land = false, end } = {}) {
    const bend = between(-0.35, 0.35), beat = between(17, 25), off = between(0, 6), c = GOLDS[Math.floor(Math.random() * 4)];
    const cx = (x0 + x1) / 2 - (y1 - y0) * bend, cy = (y0 + y1) / 2 + (x1 - x0) * bend - 40;
    let before = [x0, y0];
    add({
      life, wait: late, end,
      draw(b) {
        const k = b.t * b.t * (3 - 2 * b.t), u = 1 - k, calm = land ? 1 - k : 1;
        const x = u * u * x0 + 2 * u * k * cx + k * k * x1 + Math.sin(b.t * 9 + off) * 9 * calm;
        const y = u * u * y0 + 2 * u * k * cy + k * k * y1 + Math.sin(b.t * beat * life * 0.5 + off) * 6 * calm;
        const turn = Math.max(-0.7, Math.min(0.7, (x - before[0]) * 0.09));
        before = [x, y];
        const open = 0.25 + 0.75 * Math.abs(Math.sin(b.t * beat * life * 0.8 + off));
        g.globalAlpha = Math.min(1, b.t * 8) * (land ? 1 : Math.min(1, (1 - b.t) * 2.5));
        g.fillStyle = c;
        for (const side of [1, -1]) {
          g.save();
          g.translate(x, y);
          g.rotate(turn);
          g.scale(r * open * side, r);
          g.fill(WINGS);
          g.restore();
        }
        if (Math.random() < 0.22) dust(x, y + 4, c);
      },
    });
  }
  /* out of a point, upwards */
  function scatter(point, n, far = 260) {
    for (let i = 0; i < n; i += 1) {
      const a = between(-Math.PI * 0.95, -Math.PI * 0.05), d = far * between(0.45, 1.15);
      fly(point, [point[0] + Math.cos(a) * d, point[1] + Math.sin(a) * d], { life: between(1, 2.1), late: between(0, 0.35) });
    }
  }
  /* from the edges of the window onto a frame */
  function gather(el, n, late = 0) {
    const r = el.getBoundingClientRect();
    for (let i = 0; i < n; i += 1) {
      const side = i % 4, k = Math.random();
      const goal = side < 2 ? [r.left + r.width * k, side ? r.bottom : r.top] : [side === 2 ? r.left : r.right, r.top + r.height * k];
      const a = Math.random() * Math.PI * 2, d = between(260, 620);
      fly([goal[0] + Math.cos(a) * d, goal[1] + Math.sin(a) * d], goal, { life: between(0.9, 1.7), late: late + between(0, 0.5), end: () => dust(...goal, "#f3d98f") });
    }
  }
  /* One stroke of red */
  function slash([x0, y0], [x1, y1], colour, late = 0) {
    const d = Math.hypot(x1 - x0, y1 - y0) || 1, nx = -(y1 - y0) / d, ny = (x1 - x0) / d;
    add({
      life: 0.45, wait: late,
      draw(b) {
        const k = 1 - (1 - Math.min(1, b.t / 0.35)) ** 2, thick = 9 * (1 - Math.max(0, b.t - 0.25) / 0.75);
        const ex = x0 + (x1 - x0) * k, ey = y0 + (y1 - y0) * k, mx = (x0 + ex) / 2, my = (y0 + ey) / 2;
        g.globalAlpha = 1;
        g.fillStyle = colour;
        g.beginPath();
        g.moveTo(x0, y0);
        g.lineTo(mx + (nx * thick) / 2, my + (ny * thick) / 2);
        g.lineTo(ex, ey);
        g.lineTo(mx - (nx * thick) / 2, my - (ny * thick) / 2);
        g.fill();
      },
    });
  }

  /* ---------- The message window prints its line ----------
     The words stay in the page, only their ink comes later. A click shows the rest. */
  async function print(box, late = 0) {
    const line = $(".window p", box);
    const page = document.createTreeWalker(line, NodeFilter.SHOW_TEXT, (n) => (n.parentElement.closest(".cursor") ? 2 : 1));
    const nodes = [];
    while (page.nextNode()) nodes.push(page.currentNode);
    const parts = nodes.map((node) => {
      const words = node.data, shown = document.createElement("span"), rest = document.createElement("span");
      rest.className = "unsaid";
      rest.textContent = words;
      node.replaceWith(shown, rest);
      return { node, words, shown, rest };
    });
    box.classList.add("typing");
    let skip = false;
    const hurry = () => { skip = true; };
    box.addEventListener("click", hurry);
    await wait(late);
    for (const p of parts) {
      for (let i = 0; i < p.words.length && !skip && on(); i += 1) {
        p.shown.textContent = p.words.slice(0, i + 1);
        p.rest.textContent = p.words.slice(i + 1);
        if (/\s/.test(p.words[i]) && /\s/.test(p.words[i + 1] || "")) continue; // the source's own line breaks
        await wait(/[.:。：]/.test(p.words[i]) ? 110 : 22);
      }
      p.rest.remove();
      p.shown.replaceWith(p.node);
    }
    box.removeEventListener("click", hurry);
    box.classList.remove("typing");
  }

  /* ---------- What happens when a part of a page is reached, once ---------- */
  const arrivals = new Map();
  const reach = (part) => {
    eye.unobserve(part);
    const reached = arrivals.get(part) || []; // the observer can name the same part twice
    arrivals.delete(part);
    reached.forEach(([el, then]) => {
      el.classList.replace("wait", "arrive");
      if (then) then(el);
    });
  };
  const eye = new IntersectionObserver((entries) => entries.forEach((e) => {
    // a quarter of it, or, for what is taller than a small window, a good part of the window
    if (e.intersectionRatio >= 0.25 || e.intersectionRect.height >= innerHeight * 0.35) reach(e.target);
  }), { threshold: [0.02, 0.05, 0.1, 0.15, 0.2, 0.25], rootMargin: "0px 0px -4% 0px" });
  // `by` is what has to come into view. A closed frame is too narrow to be seen itself.
  const watch = (el, then, by = el) => {
    el.classList.add("wait");
    arrivals.set(by, [...(arrivals.get(by) || []), [el, then]]);
    eye.observe(by);
  };
  // the keyboard can get to a link before enough of its part is in view
  document.addEventListener("focusin", (e) => [...arrivals.keys()].forEach((part) => part.contains(e.target) && reach(part)));
  /* A release entry is taller than the window, so it is watched by its head */
  const tall = new IntersectionObserver((entries) => entries.forEach((e) => {
    if (!e.isIntersecting) return;
    tall.unobserve(e.target);
    const box = e.target.closest(".wait");
    if (box) box.classList.replace("wait", "arrive");
  }), { rootMargin: "0px 0px -8% 0px" });

  function arrive(from) {
    all(".release-entry, .systems .system, .stack > .panel", from).forEach((el) => {
      el.classList.add("wait");
      tall.observe($(".release-head, h2, h3", el) || el);
    });
    const latest = $(".release-entry.latest", from);
    if (latest) wait(350).then(() => on() && scrollY < 80 && slash(at(latest, -0.02, 0), at(latest, 1.02, 0), "#ff4a4a"));
  }
  arrive(document);

  const hero = $(".hero-shot");
  all(".gframe").forEach((frame) => {
    if (hero && hero.contains(frame)) return;
    watch(frame, () => {
      wait(1700).then(() => frame.classList.remove("arrive")); // after the touch buttons, the last to come in
      if (innerWidth > 860 && frame.matches("a")) gather(frame, 9);
    }, frame.parentElement);
  });
  all(".feature .numeral, .trio, .people, .tools, .needs").forEach((el) => watch(el));

  /* Each line of the red truth is struck in */
  all(".red-truth").forEach((box) => {
    all("li", box).forEach((li, i) => li.style.setProperty("--n", i));
    watch(box, () => {
      const r = box.getBoundingClientRect();
      slash([r.left - 30, r.bottom + 14], [r.right + 40, r.top - 18], "#ff4a4a");
      all("li", box).forEach((li, i) => slash(at(li, -0.01, 0.95), at(li, 0.9, 0.95), "#ff5a5a", 0.32 + i * 0.26));
    });
  });

  /* A butterfly lands on every extra */
  all(".extras").forEach((box) => watch(box, () => all("li", box).forEach((li, i) => {
    const r = li.getBoundingClientRect(), seat = [r.left + 11, r.top + parseFloat(getComputedStyle(li).fontSize) * 0.3 + 7];
    fly([seat[0] + between(240, 520), seat[1] - between(160, 320)], seat, { life: 1.5, late: i * 0.28, r: 1, land: true, end: () => li.classList.add("landed") });
  })));

  /* The epitaph: one butterfly goes from twilight to twilight, and each lights as it lands */
  all(".twilights").forEach((box) => watch(box, () => {
    const steps = all("li", box);
    const hop = (i, from) => {
      const goal = at($("b", steps[i]), 0.35, -0.05);
      fly(from, goal, {
        life: i ? 0.62 : 1.1, r: 1.5, land: true,
        end() {
          steps[i].classList.add("lit");
          if (steps[i + 1]) hop(i + 1, goal);
          else if (on()) scatter(goal, 16, 200);
        },
      });
    };
    hop(0, at(box, 0.7, -0.4));
  }));

  /* ---------- Played by touch ----------
     The strokes are shown as light on the picture; a tap on it leaves the ring that the game's own touches leave. */
  const screen = $(".hand-screen");
  if (screen) {
    const pads = all(".pad", screen), rows = all(".gestures li");
    const mark = (x, y, frames, time) => {
      if (!on()) return;
      const light = document.createElement("i");
      light.className = "touch";
      light.style.left = `${x}%`;
      light.style.top = `${y}%`;
      screen.append(light);
      light.animate(frames, { duration: time, easing: "cubic-bezier(0.4, 0, 0.3, 1)" }).finished.then(() => light.remove(), () => light.remove());
    };
    const ring = (x, y) => mark(x, y, [{ transform: "scale(0.3)", opacity: 1 }, { transform: "scale(4)", opacity: 0 }], 650);
    const move = (x, y, right, down) => {
      ring(x, y);
      const dx = (right / 100) * screen.clientWidth, dy = (down / 100) * screen.clientHeight;
      for (let i = 0; i < 7; i += 1) {
        const from = `translate(${(-dx * i) / 40}px, ${(-dy * i) / 40}px)`, size = 1 - i * 0.11;
        mark(x, y, [{ transform: `scale(${size})`, opacity: 0.9 - i * 0.12 }, { transform: `translate(${dx}px, ${dy}px) ${from} scale(${size})`, opacity: 0.9 - i * 0.12, offset: 0.75 }, { transform: `translate(${dx}px, ${dy}px) scale(${size * 0.4})`, opacity: 0 }], 750 + i * 55);
      }
    };
    const strokes = {
      right: () => move(34, 45, 32, 0),
      left: () => move(66, 45, -32, 0),
      down: () => move(50, 24, 0, 46),
      hold: () => { mark(50, 45, [{ transform: "scale(1)" }, { transform: "scale(1)", offset: 0.85 }, { transform: "scale(1)", opacity: 0 }], 1300); [0, 350, 700].forEach((late) => wait(late).then(() => ring(50, 45))); },
      pinch: () => { move(47, 48, -14, 20); move(53, 42, 14, -20); },
    };
    let shown = false, rest = 0;
    const play = (row) => {
      shown = true;
      rows.forEach((r) => r.classList.toggle("played", r === row));
      clearTimeout(rest);
      rest = setTimeout(() => row.classList.remove("played"), 1500);
      strokes[row.dataset.stroke]();
    };
    rows.forEach((row) => {
      row.addEventListener("click", () => play(row));
      row.addEventListener("pointerenter", (e) => { if (e.pointerType === "mouse") play(row); });
    });
    const press = (pad) => {
      pad.classList.add("pressed");
      wait(260).then(() => pad.classList.remove("pressed"));
      if (!on()) return;
      if (pad === pads[2]) $("img", screen).animate([{ filter: "brightness(2.6)" }, { filter: "none" }], { duration: 500, easing: "ease-out" });
      else scatter(at(pad), 5, 130);
    };
    screen.addEventListener("click", (e) => {
      const r = screen.getBoundingClientRect(), pad = e.target.closest(".pad");
      ring(((e.clientX - r.left) / r.width) * 100, ((e.clientY - r.top) / r.height) * 100);
      if (pad) press(pad);
    });
    // reached for the first time: the three buttons come in, and one stroke shows what the list is about
    watch($(".gestures"), () => wait(1500).then(() => { if (!shown) play(rows[0]); }));
  }

  all(".feature .speech").forEach((box) => watch(box, () => print(box, 250)));

  /* ---------- The opening, on the front page ---------- */
  if (hero) {
    // a frame later: only then has the page's head taken .dawn away for who comes from another page
    requestAnimationFrame(() => {
      const opening = root.classList.contains("dawn");
      if (scrollY >= innerHeight * 0.5) return;
      if (opening && hero.getBoundingClientRect().top < innerHeight) gather($(".gframe", hero), innerWidth < 860 ? 16 : 44, 0.1);
      print($(".speech", hero), opening ? 1500 : 300);
    });
    setTimeout(() => root.classList.remove("dawn"), 3200);
  }

  /* ---------- Far jumps inside a page turn the board over, as going to another page does (style.css) ---------- */
  document.addEventListener("click", (e) => {
    const link = e.target.closest && e.target.closest('a[href^="#"]');
    if (!link || e.defaultPrevented || e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || !on() || !document.startViewTransition) return;
    const target = document.getElementById(link.hash.slice(1));
    if (!target) return;
    const goal = Math.min(target.getBoundingClientRect().top + scrollY - 16, root.scrollHeight - innerHeight);
    if (Math.abs(goal - scrollY) < innerHeight * 0.7) return;
    e.preventDefault();
    const change = document.startViewTransition(() => {
      if (location.hash !== link.hash) history.pushState(null, "", link.hash);
      scrollTo({ top: goal, behavior: "instant" });
      target.setAttribute("tabindex", "-1");
      target.focus({ preventScroll: true });
    });
    change.ready.catch(() => { /* the browser skipped it; the page has moved all the same */ });
    change.finished.then(() => on() && scatter(at(target, 0.06, 0).map((v, i) => (i ? Math.max(20, v) : v)), 9, 170));
  });

  /* ---------- Gold answers the hand ---------- */
  all(".btn.play").forEach((btn) => btn.addEventListener("click", (e) => {
    if (on()) scatter(e.detail ? [e.clientX, e.clientY] : at(btn), 20, 240);
  }));

  /* ---------- The cat box ----------
     It ships empty. Whoever opens it finds something else each time. */
  const zh = root.lang.toLowerCase().startsWith("zh");
  const FOUND = zh
    ? ["你往盒子里看了一眼：满是黄金蝴蝶。", "你又看了一眼：里面有只猫，活得好好的。", "你合上了盒子。现在一切真实都重新成为可能。"]
    : ["You looked inside: golden butterflies.", "You looked again: a cat, very much alive.", "You closed it. Now every truth is possible again."];
  all(".needs-head").forEach((head) => {
    const icon = $(".catbox-icon", head), line = $(".box-line", head), says = line.textContent;
    const button = document.createElement("button");
    button.type = "button";
    button.className = "catbox-open";
    button.setAttribute("aria-label", zh ? "打开猫箱" : "Open the cat box");
    icon.replaceWith(button);
    button.append(icon);
    line.setAttribute("aria-live", "polite");
    let times = 0, rest = 0;
    button.addEventListener("click", () => {
      const what = times % FOUND.length;
      times += 1;
      line.textContent = FOUND[what];
      button.classList.toggle("opened", what < 2); // the third time it is shut again
      if (on() && what < 2) scatter(at(button, 0.5, 0.3), what ? 4 : 34, what ? 120 : 340);
      clearTimeout(rest);
      rest = setTimeout(() => {
        line.textContent = says;
        button.classList.remove("opened");
        if (times % FOUND.length === 2) times = 0; // it has shut by itself
      }, 5000);
    });
  });

  return { arrive };
})();
