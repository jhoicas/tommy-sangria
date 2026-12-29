// Chat de ayuda. Todo el texto entra con textContent: nada de lo que llega se interpreta como HTML.
(() => {
  "use strict";
  const open = document.querySelector(".chat-open");
  if (!open) return;
  const make = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e; };
  let box, log, input, busy = false;

  function build() {
    box = make("section", "chat");
    box.setAttribute("role", "dialog");
    box.setAttribute("aria-labelledby", "chat-t");
    const head = make("div", "chat-head"), title = make("h2", "", "¿Dudas?"), close = make("button", "", "Cerrar");
    title.id = "chat-t"; close.type = "button";
    close.addEventListener("click", hide);
    head.append(title, close);
    log = make("div", "chat-log");
    log.setAttribute("role", "log"); log.setAttribute("aria-live", "polite"); log.tabIndex = 0;
    log.setAttribute("aria-label", "Conversación");
    const form = make("form");
    input = make("input");
    input.type = "text"; input.maxLength = 300; input.required = true; input.autocomplete = "off";
    input.setAttribute("aria-label", "Tu pregunta"); input.placeholder = "Escribe tu pregunta";
    const send = make("button", "btn", "Enviar"); send.type = "submit";
    form.append(input, send);
    form.addEventListener("submit", (e) => { e.preventDefault(); ask(input.value); });
    box.addEventListener("keydown", (e) => { if (e.key === "Escape") hide(); });
    box.append(head, log, form);
    document.body.append(box);
    starters();
  }

  function add(el) { log.append(el); log.scrollTop = log.scrollHeight; }

  async function starters() {
    add(make("p", "bot", "Hola. Pregúntame lo que necesites."));
    try {
      const r = await fetch("/api/chat");
      if (!r.ok) return;
      const d = await r.json();
      if (d.saludo) log.firstChild.textContent = d.saludo;
      for (const q of d.sugerencias) {
        const b = make("button", "", q); b.type = "button";
        b.addEventListener("click", () => { ask(q); input.focus(); });
        add(b);
      }
    } catch { /* sin sugerencias también se puede preguntar */ }
  }

  async function ask(text) {
    text = text.trim();
    if (!text || busy) return;
    busy = true;
    input.value = "";
    add(make("p", "me", text));
    let answer, link;
    try {
      const r = await fetch("/api/chat", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ pregunta: text }) });
      if (r.status === 429) answer = "Vas muy rápido. Espera un minuto y vuelve a preguntar.";
      else if (!r.ok) throw new Error(r.status);
      else { const d = await r.json(); answer = d.respuesta; link = d.whatsapp; }
    } catch { answer = "No pudimos conectar. Revisa tu internet y vuelve a intentarlo."; }
    add(make("p", "bot", answer || "No tengo esa respuesta. Sigamos por WhatsApp y te atendemos."));
    // Solo se ofrecen enlaces de WhatsApp, venga lo que venga en la respuesta.
    if (link && link.startsWith("https://wa.me/")) {
      const a = make("a", answer ? "link" : "btn", answer ? "Seguir por WhatsApp" : "Abrir WhatsApp");
      a.href = link; a.target = "_blank"; a.rel = "noopener noreferrer";
      add(a);
    }
    busy = false;
  }

  function hide() { box.hidden = true; open.hidden = false; open.focus(); }

  open.setAttribute("role", "button");
  const show = (e) => { e.preventDefault(); if (!box) build(); box.hidden = false; open.hidden = true; log.scrollTop = log.scrollHeight; input.focus(); };
  open.addEventListener("click", show);
  open.addEventListener("keydown", (e) => { if (e.key === " ") show(e); });
})();
