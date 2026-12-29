// Verificación en navegador real. Uso: node tests/navegador.cjs  (con el servidor en marcha)
const { chromium } = require("playwright");
const BASE = process.env.BASE || "http://localhost:8080";
let failed = 0;
const check = (ok, name, extra = "") => { if (!ok) failed++; console.log(`${ok ? "ok   " : "FALLA"} ${name}${ok ? "" : " " + extra}`); };
const SIZES = [[320, 640], [360, 740], [390, 844], [768, 1024], [1024, 768], [1440, 900], [1920, 1080]];
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const jump = (p, y) => p.evaluate((y) => scrollTo({ top: y, behavior: "instant" }), y);
const settle = async (p) => {
  await p.evaluate(() => { window.__s = null; window.__n = 0; });
  await wait(120);
  return p.waitForFunction(() => {
  const s = JSON.stringify([...document.querySelectorAll(".flow-body")].map((e) => e.style.strokeDasharray)) + document.querySelector(".flow-tip").style.transform;
  const same = window.__s === s ? (window.__n = (window.__n || 0) + 1) : (window.__n = 0);
  window.__s = s; return same > 6;
}, null, { polling: 50, timeout: 8000 });
};
const state = (p) => p.evaluate(() => JSON.stringify({
  dash: [...document.querySelectorAll(".flow-body")].map((e) => e.style.strokeDasharray),
  tip: document.querySelector(".flow-tip").style.transform, fill: document.querySelector(".final-glass .fill").style.transform,
  on: document.querySelectorAll(".step-drop.on").length,
}));

async function open(browser, opts = {}) {
  const c = await browser.newContext({ viewport: { width: 1440, height: 900 }, ...opts });
  const p = await c.newPage();
  p.problems = [];
  p.on("console", (m) => { if (["error", "warning"].includes(m.type())) p.problems.push(m.text()); });
  p.on("pageerror", (e) => p.problems.push(e.message));
  return p;
}

async function layout(browser, [width, height]) {
  const p = await open(browser, { viewport: { width, height } });
  for (const path of ["/", "/catalogo", "/producto/caja-sangria-y-quesos", "/reservar", "/privacidad", "/entregas/jamundi"]) {
    await p.goto(BASE + path);
    if (path === "/") await p.locator("[data-add]").first().click();
    await p.evaluate(() => document.fonts.ready);
    await wait(150);
    const bad = await p.evaluate(() => {
      const out = [], vw = document.documentElement.clientWidth;
      if (document.documentElement.scrollWidth > vw) out.push("desborde horizontal");
      const texts = [];
      const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      while (walk.nextNode()) {
        const n = walk.currentNode, el = n.parentElement;
        if (!n.data.trim() || el.closest(".skip, .toast, script, .step-drop") || (el.closest(".top") && getComputedStyle(el).position !== "fixed") || !el.checkVisibility()) continue;
        const r = document.createRange(); r.selectNodeContents(n);
        for (const b of r.getClientRects()) {
          if (b.left < -1 || b.right > vw + 1) out.push("fuera de pantalla: " + n.data.trim().slice(0, 30));
          texts.push({ n, el, x0: b.left, x1: b.right, y0: b.top + 4, y1: b.bottom - 4 });
        }
      }
      for (let i = 0; i < texts.length; i++) for (let j = i + 1; j < texts.length; j++) {
        const a = texts[i], b = texts[j];
        if (a.n !== b.n && a.x0 < b.x1 - 1 && b.x0 < a.x1 - 1 && a.y0 < b.y1 && b.y0 < a.y1) out.push(`encimado: ${a.n.data.slice(0, 20)} / ${b.n.data.slice(0, 20)}`);
      }
      const head = [...document.querySelectorAll(".brand, .cart, .nav a")].map((e) => e.getBoundingClientRect());
      for (let i = 0; i < head.length; i++) for (let j = i + 1; j < head.length; j++) {
        const a = head[i], b = head[j];
        if (a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1) out.push("cabecera encimada");
      }
      if (document.querySelector(".cart").getBoundingClientRect().top > document.querySelector(".brand").getBoundingClientRect().bottom) out.push("cabecera partida");
      for (const path of document.querySelectorAll(".flow-body")) {
        const svg = path.ownerSVGElement.getBoundingClientRect();
        if (!svg.width) continue;
        const half = parseFloat(getComputedStyle(path).strokeWidth) / 2, len = path.getTotalLength();
        for (let k = 0; k <= 60; k++) {
          const q = path.getPointAtLength(len * k / 60), x = svg.left + q.x, y = svg.top + q.y;
          const t = texts.find((t) => x + half > t.x0 && x - half < t.x1 && y > t.y0 && y < t.y1);
          if (t) out.push("hilo sobre texto: " + t.n.data.slice(0, 30));
        }
      }
      for (const e of document.querySelectorAll("main a.btn, main button, .cart, .nav a")) {
        const b = e.getBoundingClientRect(); if (b.width && b.height < 40 && !e.matches(".link")) out.push("objetivo táctil pequeño: " + e.textContent);
      }
      return [...new Set(out)];
    });
    check(!bad.length, `${width}px ${path} sin cortes ni encimados`, bad.join(" | "));
  }
  check(!p.problems.length, `${width}px consola y CSP limpias`, p.problems.join(" | "));
  await p.context().close();
}

async function motion(browser, name, opts) {
  const p = await open(browser, opts);
  await p.goto(BASE);
  const H = await p.evaluate(() => document.documentElement.scrollHeight - innerHeight);
  const ys = [0, .2, .45, .7, 1].map((f) => Math.round(H * f)), down = [], up = [];
  for (const y of ys) { await jump(p, y); await settle(p); down.push(await state(p)); }
  for (const y of [...ys].reverse()) { await jump(p, y); await settle(p); up.unshift(await state(p)); }
  check(new Set(down).size === ys.length, `${name}: el hilo avanza en cada punto`);
  check(down.every((s, i) => s === up[i]), `${name}: al subir vuelve exactamente al mismo estado`);
  check(JSON.parse(down.at(-1)).fill === "translateY(0px)" && JSON.parse(down[0]).on === 0 && JSON.parse(down.at(-1)).on === 3, `${name}: copa llena al final y pasos encendidos`);
  if (opts.hasTouch) {
    const cdp = await p.context().newCDPSession(p);
    const a = await state(p);
    await swipe(cdp, -500); await settle(p); const b = await state(p), y = await p.evaluate(() => scrollY);
    for (let i = 0; i < 3; i++) await swipe(cdp, 500);
    await settle(p);
    check(y > 200 && a !== b && (await state(p)) === a, `${name}: funciona con el dedo en ambos sentidos`, `scroll ${y}`);
  }
  // Giro del dispositivo a mitad de página
  const { width, height } = p.viewportSize();
  await jump(p, H / 2); await p.setViewportSize({ width: height, height: width }); await wait(400); await settle(p);
  check(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth && !document.querySelector(".flow-body").getAttribute("d").includes("NaN")), `${name}: se recalcula al girar`);
  check(!p.problems.length, `${name}: sin errores`, p.problems.join(" | "));
  await p.context().close();
}

// Dedo que arrastra: negativo baja por la página, positivo sube.
async function swipe(cdp, dy) {
  const y0 = dy < 0 ? 700 : 200, touch = (type, y) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: type === "touchEnd" ? [] : [{ x: 180, y }] });
  await touch("touchStart", y0);
  for (let i = 1; i <= 20; i++) { await touch("touchMove", y0 + dy * i / 20); await wait(8); }
  await touch("touchEnd");
}

const soon = () => new Date(Date.now() + 9 * 864e5).toISOString().slice(0, 10);

async function booking(browser) {
  const p = await open(browser, { viewport: { width: 390, height: 844 } });
  await p.goto(BASE);
  const tint = p.locator('[data-add="1"]').first();
  await tint.click(); await tint.focus(); await p.keyboard.press("Space");
  await p.locator('[data-add="9"]').first().click();
  check((await p.locator(".cart-count").textContent()) === "3", "agregar con clic y teclado suma al pedido");
  await p.goto(BASE + "/reservar");
  check((await p.locator(".sum-total strong").textContent()) === "$175.000", "el resumen calcula el total");
  await p.fill("#n9", "Feliz cumpleaños");
  await p.locator("label.choice", { hasText: "Jamundí" }).click();
  await p.fill("#f-direccion", "Calle 10 # 5-20, Centro");
  const slots = p.waitForResponse(/api\/franjas/);
  await p.fill("#f-fecha", soon()); await p.locator("#f-fecha").blur(); check((await slots).ok(), "consulta las franjas del día");
  await p.locator("label.choice", { hasText: "2:00" }).click();
  await p.fill("#f-nombre", "Prueba Navegador"); await p.fill("#f-celular", "12");
  await p.check("#f-mayor"); await p.check("#f-datos");
  await p.click("button[type=submit]"); await p.waitForSelector("#errores");
  check((await p.inputValue("#f-nombre")) === "Prueba Navegador" && (await p.inputValue("#n9")) === "Feliz cumpleaños", "con un error se conserva lo escrito");
  check(await p.evaluate(() => document.activeElement.id === "errores"), "el foco va al aviso de error");
  await p.fill("#f-celular", "300 123 4567");
  await p.click("button[type=submit]"); await p.waitForURL(/\/pedido\/[0-9a-f]{32}$/);
  const wa = decodeURIComponent(await p.locator(".close-card a.btn").getAttribute("href"));
  check(["573153010007", "2 x Sangría tinta", "$175.000", "Jamundí", "2:00 p. m.", "Feliz cumpleaños"].every((t) => wa.includes(t)), "WhatsApp lleva el resumen completo", wa);
  check(await p.evaluate(() => localStorage.getItem("ts-pedido") === "{}"), "el pedido local se vacía");
  const other = p.problems.filter((t) => !/422/.test(t));
  check(!other.length, "reserva sin errores de consola ni CSP", other.join(" | "));
  if (process.env.SHOTS) await p.screenshot({ path: process.env.SHOTS + "/pedido.png", fullPage: true });
  await p.context().close();
}

async function noJs(browser) {
  const p = await open(browser, { javaScriptEnabled: false, viewport: { width: 390, height: 844 } });
  await p.goto(BASE);
  if (process.env.SHOTS) await p.screenshot({ path: process.env.SHOTS + "/sinjs.png", fullPage: true });
  check(await p.locator(".flow-narrow").first().isVisible(), "sin JS: el hilo se ve");
  await p.locator('[data-add="3"]').first().click();
  check((await p.inputValue("#q3")) === "1", "sin JS: Agregar lleva a la reserva con el producto");
  await p.locator("label.choice", { hasText: "Cali" }).click();
  await p.fill("#f-direccion", "Carrera 1 # 2-3, Granada"); await p.fill("#f-fecha", soon());
  await p.locator("label.choice", { hasText: "10:00" }).click();
  await p.fill("#f-nombre", "Sin Script"); await p.fill("#f-celular", "3001234567");
  // Sin JS, Playwright no puede medir si el elemento está quieto durante el scroll suave.
  await p.check("#f-mayor", { force: true }); await p.check("#f-datos", { force: true });
  await p.locator("button[type=submit]").press("Enter"); await p.waitForURL(/\/pedido\//, { timeout: 5000 }).catch(() => {});
  check(/\/pedido\//.test(p.url()), "sin JS: la reserva se completa", p.url());
  await p.context().close();
}

async function calm(browser) {
  const p = await open(browser, { reducedMotion: "reduce" });
  await p.goto(BASE); await wait(300);
  const a = await state(p); await jump(p, 2500); await wait(300);
  check(a === (await state(p)) && !(await p.locator(".flow-tip").isVisible()) && JSON.parse(a).dash.some((d) => d === "none"), "movimiento reducido: hilo completo y quieto");
  await p.context().close();
}

async function keyboard(browser) {
  const p = await open(browser);
  for (const path of ["/", "/reservar"]) {
    await p.goto(BASE + path); await p.keyboard.press("Tab");
    check(await p.evaluate(() => document.activeElement.matches(".skip")), `teclado ${path}: primero «Saltar al contenido»`);
    let hidden = [], count = 0;
    for (; count < 90; count++) {
      await p.keyboard.press("Tab");
      const r = await p.evaluate(() => {
        const e = document.activeElement; if (e === document.body) return null;
        const t = e.matches(".choice input") ? e.nextElementSibling : e, s = getComputedStyle(t), b = t.getBoundingClientRect();
        const covered = !e.closest(".top") && b.bottom < document.querySelector(".top").getBoundingClientRect().bottom;
        return { ok: s.outlineStyle !== "none" && !covered, name: e.id || e.textContent.slice(0, 30) };
      });
      if (!r) break;
      if (!r.ok) hidden.push(r.name);
    }
    check(count > 10 && !hidden.length, `teclado ${path}: foco visible en ${count} controles`, hidden.join(" | "));
  }
  await p.context().close();
}

async function speed(browser) {
  const p = await open(browser, { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, hasTouch: true });
  const cdp = await p.context().newCDPSession(p);
  await cdp.send("Network.enable");
  await cdp.send("Network.emulateNetworkConditions", { offline: false, latency: 150, downloadThroughput: 2e5, uploadThroughput: 1e5 });
  await cdp.send("Emulation.setCPUThrottlingRate", { rate: 4 });
  let bytes = 0; cdp.on("Network.loadingFinished", (e) => { bytes += e.encodedDataLength; });
  await p.addInitScript(() => {
    window.v = { lcp: 0, cls: 0 };
    new PerformanceObserver((l) => l.getEntries().forEach((e) => { v.lcp = e.startTime; })).observe({ type: "largest-contentful-paint", buffered: true });
    new PerformanceObserver((l) => l.getEntries().forEach((e) => { if (!e.hadRecentInput) v.cls += e.value; })).observe({ type: "layout-shift", buffered: true });
  });
  await p.goto(BASE, { waitUntil: "networkidle" }); await wait(800);
  await p.evaluate(() => { window.f = []; let l = performance.now(); const t = (n) => { f.push(n - l); l = n; requestAnimationFrame(t); }; requestAnimationFrame(t); });
  for (let i = 0; i < 8; i++) await swipe(cdp, -500);
  const moved = await p.evaluate(() => scrollY);
  const r = await p.evaluate(() => { f.sort((a, b) => a - b); return { ...v, p50: f[f.length >> 1], p95: f[Math.floor(f.length * .95)], n: f.length }; });
  console.log(`      4G lenta y CPU 4x: LCP ${Math.round(r.lcp)} ms, CLS ${r.cls.toFixed(3)}, ${(bytes / 1024).toFixed(0)} KB, cuadro p50 ${r.p50.toFixed(1)} ms, p95 ${r.p95.toFixed(1)} ms en ${moved} px`);
  check(moved > 2000 && r.p95 < 34, "animación fluida al deslizar");
  check(r.lcp > 0 && r.lcp < 2500 && r.cls < .1, "LCP y CLS dentro de lo recomendado");
  await p.context().close();
}

(async () => {
  const browser = await chromium.launch();
  const run = (f, ...a) => f(browser, ...a).catch((e) => check(false, f.name, e.message));
  await Promise.all(SIZES.map((s) => run(layout, s)));
  await Promise.all([
    run(motion, "celular", { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true }),
    run(motion, "tableta", { viewport: { width: 820, height: 1180 }, hasTouch: true, isMobile: true }),
    run(motion, "escritorio", {}), run(calm), run(noJs), run(booking), run(keyboard),
  ]);
  await run(speed); // sola, para medir sin carga
  await browser.close();
  console.log(failed ? `${failed} FALLAS` : "Todo en orden");
  process.exit(failed ? 1 : 0);
})();
