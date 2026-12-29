(() => {
  "use strict";
  for (const f of document.querySelectorAll("form")) {
    f.addEventListener("submit", (e) => {
      if (f.dataset.confirm && !confirm(f.dataset.confirm)) { e.preventDefault(); return; }
      // Un segundo clic no repite la acción.
      setTimeout(() => f.querySelectorAll("button").forEach((b) => { b.disabled = true; }), 0);
    });
  }
  addEventListener("pageshow", () => document.querySelectorAll("button:disabled").forEach((b) => { b.disabled = false; }));

  // Avisa si se sale con cambios sin guardar.
  let dirty = false;
  document.addEventListener("input", (e) => { if (e.target.closest(".sheet[method=post], form.sheet")) dirty = true; });
  document.addEventListener("submit", () => { dirty = false; });
  addEventListener("beforeunload", (e) => { if (dirty) e.preventDefault(); });
})();
