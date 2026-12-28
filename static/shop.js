// Pedido guardado en este dispositivo. El servidor vuelve a validar productos, precios y cupo.
(() => {
  "use strict";
  const KEY = "ts-pedido", MAX = 20;
  const $ = (s, el = document) => el.querySelector(s);
  const $$ = (s, el = document) => [...el.querySelectorAll(s)];
  const calm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
  const cop = (n) => "$" + String(n).replace(/\B(?=(\d{3})+$)/g, ".");
  const make = (tag, text, cls) => {
    const el = document.createElement(tag);
    if (text) el.textContent = text;
    if (cls) el.className = cls;
    return el;
  };

  let memory = {};
  function read() {
    try {
      const raw = JSON.parse(localStorage.getItem(KEY) || "{}");
      const out = {};
      for (const [id, q] of Object.entries(raw)) if (/^\d+$/.test(id) && Number.isInteger(q) && q > 0 && q <= MAX) out[id] = q;
      return out;
    } catch { return memory; }
  }
  function write(cart) {
    memory = cart;
    try { localStorage.setItem(KEY, JSON.stringify(cart)); } catch { /* modo privado: queda en memoria */ }
    badge();
  }
  function badge() {
    const n = Object.values(read()).reduce((a, b) => a + b, 0);
    const link = $(".cart"), count = $(".cart-count");
    if (!link) return;
    link.classList.toggle("has-items", n > 0);
    count.hidden = n === 0;
    count.textContent = n;
    link.setAttribute("aria-label", n ? `Mi pedido, ${n} ${n === 1 ? "producto" : "productos"}` : "Mi pedido, vacío");
  }

  let timer;
  function toast(text, href, action) {
    const box = $(".toast");
    if (!box) return;
    box.replaceChildren(text);
    if (href) { const a = make("a", action); a.href = href; box.append(a); }
    box.classList.add("show");
    clearTimeout(timer);
    timer = setTimeout(() => { if (!box.matches(":focus-within, :hover")) box.classList.remove("show"); }, 5000);
  }

  // Una gota cae del botón a la copa del pedido.
  function pour(from) {
    const cart = $(".cart-glass");
    if (!cart || calm()) return;
    const a = from.getBoundingClientRect(), b = cart.getBoundingClientRect();
    const x0 = a.left + a.width / 2, y0 = a.top, x1 = b.left + 3, y1 = b.top;
    const drop = make("i", "", "fly");
    document.body.append(drop);
    const at = (x, y, s) => `translate(${x}px, ${y}px) rotate(45deg) scale(${s})`;
    drop.animate(
      [{ transform: at(x0, y0, .4) }, { transform: at((x0 + x1) / 2, Math.min(y0, y1) - 26, 1.3), offset: .55 }, { transform: at(x1, y1, .6) }],
      { duration: 620, easing: "cubic-bezier(.4,0,.5,1)" },
    ).finished.finally(() => drop.remove());
  }

  for (const link of $$("[data-add]")) {
    link.setAttribute("role", "button");
    const add = (e) => {
      if (e.metaKey || e.ctrlKey || e.shiftKey) return;
      e.preventDefault();
      const cart = read(), id = link.dataset.add;
      if ((cart[id] || 0) >= MAX) return toast(`Máximo ${MAX} unidades por producto.`);
      cart[id] = (cart[id] || 0) + 1;
      write(cart);
      pour(link);
      toast(`Agregado: ${link.dataset.name}`, "/reservar", "Reservar");
    };
    link.addEventListener("click", add);
    link.addEventListener("keydown", (e) => { if (e.key === " ") add(e); });
  }

  for (const b of $$("[data-copy]")) {
    if (!navigator.clipboard) continue;
    b.hidden = false;
    b.addEventListener("click", async () => {
      try { await navigator.clipboard.writeText(b.dataset.copy); toast("Llave copiada"); }
      catch { toast("No se pudo copiar. Selecciona la llave y cópiala."); }
    });
  }

  if ($("[data-clear-cart]")) write({});

  const form = $("#reserva");
  if (form) booking(form);
  badge();
  addEventListener("storage", badge);
  addEventListener("pageshow", (e) => { if (e.persisted) { if (form) location.reload(); else badge(); } });

  function booking(form) {
    const picks = $$(".pick", form);
    const input = (p) => $("input[type=number]", p);
    const qty = (p) => Math.min(MAX, Math.max(0, parseInt(input(p).value, 10) || 0));
    const more = $(".more", form), empty = $(".empty", form);
    const fromServer = form.hasAttribute("data-errors") || picks.some((p) => qty(p) > 0);

    if (!fromServer) {
      const cart = read();
      for (const p of picks) input(p).value = cart[p.dataset.id] || 0;
    }

    function sync() {
      const cart = {}, lines = [];
      let total = 0;
      for (const p of picks) {
        const q = qty(p);
        const note = $(".pick-note", p);
        if (note) note.hidden = q === 0;
        if (!q) continue;
        cart[p.dataset.id] = q;
        const sub = q * Number(p.dataset.price);
        total += sub;
        const li = make("li"), left = make("span", `${q} x ${p.dataset.name}`);
        left.append(make("small", p.dataset.label));
        li.append(left, make("span", cop(sub)));
        lines.push(li);
      }
      write(cart);
      const list = $(".sum-lines", form), sum = $(".sum-total", form);
      list.replaceChildren(...(lines.length ? lines : [make("li", "Aún no hay productos.")]));
      sum.hidden = !lines.length;
      const zone = $("input[name=zona]:checked", form);
      const fee = zone && zone.dataset.fee !== undefined ? Number(zone.dataset.fee) : null;
      $("span", sum).textContent = fee === null ? "Total sin domicilio" : "Total con domicilio";
      $("strong", sum).textContent = cop(total + (fee || 0));
      empty.hidden = lines.length > 0;
    }

    // Con productos elegidos se muestran solo esos; el resto se abre con un botón.
    function collapse(on) {
      for (const g of $$(".pick-group", form)) {
        const own = $$(".pick", g);
        own.forEach((p) => { p.hidden = on && qty(p) === 0; });
        g.hidden = own.every((p) => p.hidden);
      }
      more.hidden = !on;
    }
    collapse(picks.some((p) => qty(p) > 0));
    more.addEventListener("click", () => {
      collapse(false);
      const first = picks.find((p) => qty(p) === 0);
      if (first) input(first).focus();
    });

    for (const p of picks) {
      for (const b of $$("[data-step]", p)) {
        b.hidden = false;
        b.addEventListener("click", () => { input(p).value = Math.min(MAX, Math.max(0, qty(p) + Number(b.dataset.step))); sync(); });
      }
      input(p).addEventListener("input", sync);
      input(p).addEventListener("blur", () => { input(p).value = qty(p); });
    }
    $$("input[name=zona]", form).forEach((z) => z.addEventListener("change", sync));

    const date = $("#f-fecha"), note = $("#e-fecha");
    async function availability() {
      if (!date.value || !date.validity.valid) return;
      const asked = date.value;
      try {
        const res = await fetch(`/api/franjas?fecha=${encodeURIComponent(asked)}`);
        if (!res.ok || date.value !== asked) return;
        const { aviso, libres } = await res.json();
        note.hidden = !aviso;
        note.textContent = aviso || "";
        date.setCustomValidity(aviso || "");
        for (const s of $$("input[name=franja]", form)) {
          s.disabled = !libres.includes(Number(s.value));
          if (s.disabled) s.checked = false;
        }
      } catch { /* sin conexión: el servidor valida al enviar */ }
    }
    date.addEventListener("change", () => { date.setCustomValidity(""); availability(); });
    availability();

    form.addEventListener("submit", (e) => {
      if (!picks.some((p) => qty(p) > 0)) {
        e.preventDefault();
        const err = $("#e-productos");
        err.hidden = false;
        err.textContent = "Agrega al menos un producto a tu pedido.";
        $("#f-productos").focus();
        return;
      }
      const b = $("button[type=submit]", form);
      b.disabled = true;
      b.textContent = "Reservando";
    });
    sync();
    const errors = $("#errores");
    if (errors) errors.focus();
  }
})();
