// Recorre el panel y el chat en un navegador real. Úsalo solo contra una base de prueba: cambia datos.
// CLAVE=... node tests/navegador-panel.cjs
const { chromium } = require("playwright");
const BASE = process.env.BASE || "http://localhost:8080", USER = process.env.USUARIO || "prueba", PASS = process.env.CLAVE, SHOTS = process.env.SHOTS;
let failed = 0;
const check = (ok, name, extra = "") => { if (!ok) failed++; console.log(`${ok ? "ok   " : "FALLA"} ${name}${ok ? "" : " " + extra}`); };
const PATHS = ["/admin", "/admin/productos", "/admin/productos/1", "/admin/productos/nuevo", "/admin/textos", "/admin/avisos", "/admin/avisos/nuevo", "/admin/preguntas", "/admin/preguntas/1", "/admin/entregas", "/admin/ajustes", "/admin/cuenta"];

(async () => {
  const browser = await chromium.launch();
  const c = await browser.newContext({ viewport: { width: 1280, height: 860 }, deviceScaleFactor: SHOTS ? 2 : 1 });
  const p = await c.newPage(), problems = [];
  p.on("console", (m) => { if (["error", "warning"].includes(m.type())) problems.push(m.text()); });
  p.on("pageerror", (e) => problems.push(e.message));
  try {
    await p.goto(BASE + "/admin"); check(p.url().endsWith("/admin/entrar"), "sin sesión lleva a Entrar");
    if (SHOTS) await p.screenshot({ path: SHOTS + "/p-entrar.png" });
    await p.fill("#usuario", USER); await p.fill("#clave", PASS); await p.click("button[type=submit]");
    check(p.url().endsWith("/admin"), "entra con usuario y clave", p.url());
    check(!(await p.evaluate(() => document.cookie)).includes("sesion"), "JS no puede leer la cookie de sesión");

    await p.goto(BASE + "/admin/productos/1");
    await p.fill("#v0_precio", "46.000"); await p.locator("form.sheet button.btn").click();
    check(await p.locator(".good").isVisible(), "guardar producto confirma");
    const photo = await p.evaluate(async () => {
      const cv = new OffscreenCanvas(1200, 1500), x = cv.getContext("2d");
      x.fillStyle = "#8c1034"; x.fillRect(0, 0, 1200, 1500); x.fillStyle = "#ff9b3d"; x.beginPath(); x.arc(600, 750, 380, 0, 7); x.fill();
      return [...new Uint8Array(await (await cv.convertToBlob({ type: "image/jpeg" })).arrayBuffer())];
    });
    await p.setInputFiles("#foto", { name: "foto.jpg", mimeType: "image/jpeg", buffer: Buffer.from(photo) });
    await p.locator("section.sheet button.btn").click();
    check(await p.locator(".photo-now img").evaluate((i) => i.decode().then(() => i.naturalWidth > 0)), "la foto se sube y se ve");
    await p.setInputFiles("#foto", { name: "foto.jpg", mimeType: "image/jpeg", buffer: Buffer.from("<script>alert(1)</script>") });
    await p.locator("section.sheet button.btn").click();
    check((await p.locator(".summary-errors").textContent()).includes("no es una foto"), "un archivo falso se rechaza con explicación");

    await p.goto(BASE + "/admin/avisos/nuevo");
    await p.fill("#titulo", "Aviso de prueba"); await p.fill("#texto", "Texto del aviso de prueba."); await p.locator("form.sheet button.btn").click();
    await p.goto(BASE + "/");
    check(await p.locator(".promo", { hasText: "Aviso de prueba" }).isVisible(), "el aviso sale en la portada");
    check((await p.locator(".bottle").first().textContent()).includes("$46.000") && await p.locator(".bottle img.photo").count() === 1, "precio y foto nuevos se ven de inmediato");
    if (SHOTS) { await p.locator(".promo").scrollIntoViewIfNeeded(); await p.waitForTimeout(700); await p.locator("#sangrias").screenshot({ path: SHOTS + "/p-portada.png" }); }

    // Chat
    await p.locator(".chat-open").focus(); await p.keyboard.press("Enter");
    await p.waitForSelector(".chat-log button");
    check(await p.evaluate(() => document.activeElement.matches(".chat input")), "el chat se abre con teclado y enfoca la pregunta");
    await p.keyboard.type("¿Llegan a Jamundí?"); await p.keyboard.press("Enter");
    await p.waitForSelector(".bot:nth-last-of-type(1) ~ a, .chat-log a");
    check((await p.locator(".bot").last().textContent()).includes("Entregamos en Cali"), "el chat responde desde el panel");
    await p.keyboard.type("¿Venden <b>cerveza</b>?"); await p.keyboard.press("Enter");
    const handoff = p.locator(".chat-log a.btn"); await handoff.waitFor();
    check(decodeURIComponent(await handoff.getAttribute("href")).includes("wa.me/573153010007?text=Hola, Tommy Sangría. Tengo esta pregunta: ¿Venden <b>cerveza</b>?"), "sin respuesta pasa a WhatsApp con la pregunta");
    if (SHOTS) await p.screenshot({ path: SHOTS + "/p-chat.png" });
    await p.keyboard.press("Escape");
    check(await p.evaluate(() => document.activeElement.matches(".chat-open")), "Escape cierra y devuelve el foco");
    await p.setViewportSize({ width: 390, height: 844 }); await p.locator(".chat-open").click();
    const box = await p.locator(".chat").boundingBox();
    check(box.x >= 0 && box.x + box.width <= 390 && box.y >= 0 && box.y + box.height <= 844, "el chat cabe en celular");
    check(await p.evaluate(() => document.querySelector(".chat-log").getBoundingClientRect().bottom >= document.querySelector(".chat-log > :last-child").getBoundingClientRect().bottom), "al reabrir se ve completo el último mensaje");
    if (SHOTS) await p.screenshot({ path: SHOTS + "/p-chat-m.png" });

    for (const width of [320, 390, 820, 1280]) {
      await p.setViewportSize({ width, height: 860 });
      const bad = [];
      for (const path of PATHS) {
        await p.goto(BASE + path);
        const r = await p.evaluate(() => {
          const vw = document.documentElement.clientWidth;
          const out = [...document.querySelectorAll("main *, header *")].filter((e) => e.checkVisibility() && !e.closest("svg") && (e.getBoundingClientRect().right > vw + 1 || e.getBoundingClientRect().left < -1));
          const noLabel = [...document.querySelectorAll("input:not([type=hidden]):not([hidden]), select, textarea")].filter((e) => !e.labels?.length);
          return [document.documentElement.scrollWidth > vw && "desborde", out[0] && "fuera: " + out[0].outerHTML.slice(0, 60), noLabel[0] && "sin etiqueta: " + noLabel[0].name].filter(Boolean);
        });
        if (r.length) bad.push(path + " " + r.join(", "));
        if (SHOTS && [390, 1280].includes(width) && ["/admin/productos/1", "/admin/entregas", "/admin/productos", "/admin/ajustes"].includes(path)) await p.screenshot({ path: `${SHOTS}/p-${width}-${path.split("/").slice(2).join("-")}.png`, fullPage: true });
      }
      check(!bad.length, `panel a ${width}px sin desbordes y con etiquetas`, bad.join(" | "));
    }
    await p.setViewportSize({ width: 1280, height: 860 });
    await p.locator(".bar button").click();
    await p.goto(BASE + "/admin"); check(p.url().endsWith("/admin/entrar"), "Salir cierra la sesión");
    const other = problems.filter((t) => !/422/.test(t));
    check(!other.length, "panel y chat sin errores de consola ni CSP", other.join(" | "));
  } catch (e) { check(false, "recorrido", e.message); }
  await browser.close();
  console.log(failed ? `${failed} FALLAS` : "Todo en orden");
  process.exit(failed ? 1 : 0);
})();
