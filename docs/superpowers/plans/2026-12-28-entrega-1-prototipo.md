# Entrega 1: plan

**Goal:** prototipo navegable con catálogo, reserva completa y animación bidireccional.
**Spec:** `../specs/2026-12-28-tommy-sangria-design.md`

## Review Focus
- Doble toque en «Reservar»: un solo pedido (clave de idempotencia).
- Dos personas y un cupo: solo una lo obtiene.
- Precio o cantidad manipulados en el navegador: se ignoran o rechazan.
- Texto con HTML o saltos de línea en nombre y notas: se escapa y no altera el mensaje.
- Fecha pasada, bloqueada, día cerrado o producto pausado después de armar el pedido: error claro y sin perder datos.

## Tareas
- [ ] 1. Esquema, configuración, cabeceras de seguridad y recursos con hash (`security.rs`, `assets.rs`, `db.rs`)
- [ ] 2. Reglas de reserva (`order.rs`): `validate`, `place`, `available_slots`, con pruebas
- [ ] 3. Páginas (`views/`, `routes/`): inicio, catálogo, producto, reservar, pedido, privacidad, SEO básico
- [ ] 4. Hilo de sangría y pedido en el navegador (`static/flow.js`, `static/shop.js`)
- [ ] 5. Verificación en navegador: 5 anchos, sin JS, movimiento reducido, teclado, consola y CSP
