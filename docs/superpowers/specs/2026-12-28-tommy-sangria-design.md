# Tommy Sangría: diseño aprobado (2026-12-28)

**Para qué:** que alguien en Cali, Jamundí o Yumbo descubra la sangría, reserve fecha y franja, y cierre el pedido
sin pasarela con comisión. **Aprobado en conversación por la persona dueña del encargo.**

## Enfoques
- **A (elegido): un binario Rust con SSR** (Axum + Maud + SQLite/SQLx). Rápido, SEO, funciona sin JS, barato.
- B: API + interfaz WASM. Más pesada; exige `wasm-unsafe-eval` en la CSP.
- C: sitio estático + API. Dos piezas; republicar por cada cambio de precio.

## Decisiones
- Precios en pesos enteros; el total lo calcula el servidor; el pedido copia nombre y precio.
- Cupo por fecha y franja comprobado dentro de una transacción `BEGIN IMMEDIATE`.
- El pedido se guarda ANTES de abrir WhatsApp. El pago se marca a mano: no hay confirmación automática.
- Nunca se muestra una llave Bre-B de ejemplo: si no hay llave configurada, se dice que llega por WhatsApp.
- Chatbot por búsqueda en las preguntas frecuentes, sin IA generativa.
- CSP `default-src 'none'`, sin inline. Cookies `__Host-`. Límite por IP. Sin recursos de terceros.
- Aviso de Ley 124 de 1994, confirmación 18+, autorización de datos (Ley 1581 de 2012).
- `INDEXABLE=false` por defecto: los datos provisionales no llegan a buscadores.

## Identidad
- Color: vino `#3a0616`, sangría `#8c1034`, pulpa `#d92b52`, naranja `#ff9b3d`, hielo `#f6f1f7`, tinta `#2a0a14`.
- Tipografía: Caprasimo (titulares, forma de gota) y Figtree (texto).
- Elemento memorable: el hilo de sangría. Nace de la copa, cruza entre secciones, es la línea de tiempo de
  «cómo reservar» y llena la copa final. Lo demás se mantiene sobrio.

## Entregas
1. Sitio público, animación, catálogo y reserva. 2. Panel y chatbot. 3. SEO completo, auditoría y despliegue.
