// Hilo de sangría: su punta sigue el scroll, hacia abajo y hacia arriba.
// Cada tramo es un SVG del servidor con coordenadas 0-100; aquí se pasan a píxeles para poder medirlo.
(() => {
  "use strict";
  const root = document.documentElement;
  const svgs = [...document.querySelectorAll("svg.flow")];
  const tip = document.querySelector(".flow-tip");
  const drops = [...document.querySelectorAll(".step-drop")];
  const glass = document.querySelector(".final-glass .glass");
  const liquid = glass && glass.querySelector(".fill");
  if (!svgs.length || !tip || !liquid) return;

  const source = svgs.map((s) => s.querySelector("path").getAttribute("d"));
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  let parts = [], marks = [], rim = 0, base = 0, vh = 0, max = 1, tipHalf = 0;
  let current = null, frame = 0, last = 0;

  const scaled = (d, w, h) => {
    let i = 0;
    return d.replace(/-?[\d.]+/g, (n) => ((i++ % 2 ? h : w) * n / 100).toFixed(2));
  };

  function measure() {
    const y0 = scrollY;
    vh = innerHeight;
    max = Math.max(1, root.scrollHeight - vh);
    parts = [];
    svgs.forEach((svg, i) => {
      const box = svg.getBoundingClientRect();
      if (!box.width) return;
      const d = scaled(source[i], box.width, box.height);
      const paths = [...svg.children];
      svg.removeAttribute("viewBox");
      paths.forEach((p) => { p.removeAttribute("vector-effect"); p.setAttribute("d", d); });
      const len = paths[0].getTotalLength();
      const pts = Array.from({ length: 41 }, (_, k) => {
        const p = paths[0].getPointAtLength(len * k / 40);
        return [p.y, len * k / 40, p.x];
      });
      parts.push({ paths, len, pts, top: box.top + y0, left: box.left, h: box.height, shown: -1 });
    });
    marks = drops.map((el) => {
      const li = el.parentElement.getBoundingClientRect();
      return [el, li.top + y0 + 18];
    });
    const g = glass.getBoundingClientRect();
    rim = g.top + y0 + g.height * .07;
    // Altura de la punta sin haber bajado: siempre debe verse caer algo desde la copa de la portada.
    base = Math.max(vh * .62, Math.min(vh * .94, parts[0].top + parts[0].h * .4));
    tipHalf = tip.getBoundingClientRect().width / 2;
  }

  // Interpola largo y x del tramo a una altura dada (los tramos siempre bajan).
  function at(part, y) {
    const p = part.pts;
    let i = 1;
    while (i < p.length - 1 && p[i][0] < y) i++;
    const [ya, la, xa] = p[i - 1], [yb, lb, xb] = p[i];
    const t = yb > ya ? Math.min(1, Math.max(0, (y - ya) / (yb - ya))) : 1;
    return [la + (lb - la) * t, xa + (xb - xa) * t, Math.atan2(xb - xa, yb - ya)];
  }

  function draw(y) {
    let head = null;
    for (const part of parts) {
      const local = y - part.top;
      let shown = local <= 0 ? 0 : part.len + 2;
      if (local > 0 && local < part.h) {
        const [len, x, angle] = at(part, local);
        shown = len;
        head = [part.left + x, y, angle];
      }
      if (shown !== part.shown) {
        part.shown = shown;
        for (const p of part.paths) p.style.strokeDasharray = `${shown.toFixed(1)} ${(part.len + 10).toFixed(1)}`;
      }
    }
    for (const [el, top] of marks) el.classList.toggle("on", y >= top);
    const visible = head && y < rim;
    tip.style.visibility = visible ? "visible" : "hidden";
    if (visible) tip.style.transform = `translate(${(head[0] - tipHalf).toFixed(1)}px, ${(head[1] - tipHalf * .7).toFixed(1)}px) rotate(${(-head[2]).toFixed(3)}rad)`;
    const range = Math.max(40, Math.min(vh * .45, max + vh - rim - 20));
    const level = Math.min(1, Math.max(0, (y - rim) / range));
    liquid.style.transform = `translateY(${((1 - level) * 310).toFixed(1)}px)`;
  }

  // La punta va por debajo de la mitad de la pantalla y llega al final de la página con el final del scroll.
  const target = () => {
    const s = Math.min(max, Math.max(0, scrollY));
    return s + base + (vh - base) * s / max;
  };

  function tick(now) {
    const dt = Math.min(64, now - last || 16);
    last = now;
    const goal = target();
    current += (goal - current) * (1 - Math.exp(-dt / 110));
    const done = Math.abs(goal - current) < .4;
    if (done) current = goal;
    draw(current);
    frame = done ? 0 : requestAnimationFrame(tick);
  }
  const wake = () => {
    if (frame || calm.matches) return;
    last = 0;
    frame = requestAnimationFrame(tick);
  };

  function setup() {
    root.classList.add("flow-on");
    root.classList.toggle("flow-live", !calm.matches);
    measure();
    if (calm.matches) {
      cancelAnimationFrame(frame);
      frame = 0;
      parts.forEach((part) => part.paths.forEach((p) => { p.style.strokeDasharray = "none"; }));
      liquid.style.transform = "none";
      return;
    }
    // Primera carga arriba: el vertido empieza en el labio de la copa. Más abajo: aparece ya en su sitio.
    if (current === null) current = scrollY < 40 && parts.length ? parts[0].top : target();
    draw(current);
    wake();
  }

  let pending = 0;
  new ResizeObserver(() => {
    cancelAnimationFrame(pending);
    pending = requestAnimationFrame(setup);
  }).observe(document.body);
  addEventListener("scroll", wake, { passive: true });
  addEventListener("resize", () => { cancelAnimationFrame(pending); pending = requestAnimationFrame(setup); });
  calm.addEventListener("change", setup);
})();
