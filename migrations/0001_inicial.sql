CREATE TABLE settings (
  key   TEXT PRIMARY KEY NOT NULL,
  value TEXT NOT NULL
) STRICT;

CREATE TABLE content_blocks (
  key   TEXT PRIMARY KEY NOT NULL,
  value TEXT NOT NULL
) STRICT;

CREATE TABLE categories (
  id       INTEGER PRIMARY KEY NOT NULL,
  slug     TEXT NOT NULL UNIQUE,
  name     TEXT NOT NULL,
  intro    TEXT NOT NULL,
  position INTEGER NOT NULL
) STRICT;

CREATE TABLE products (
  id             INTEGER PRIMARY KEY NOT NULL,
  category_id    INTEGER NOT NULL REFERENCES categories(id),
  slug           TEXT NOT NULL UNIQUE,
  name           TEXT NOT NULL,
  summary        TEXT NOT NULL,
  description    TEXT NOT NULL,
  art            TEXT NOT NULL,
  alcoholic      INTEGER NOT NULL DEFAULT 0 CHECK (alcoholic IN (0,1)),
  personalizable INTEGER NOT NULL DEFAULT 0 CHECK (personalizable IN (0,1)),
  active         INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0,1)),
  position       INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE TABLE product_variants (
  id         INTEGER PRIMARY KEY NOT NULL,
  product_id INTEGER NOT NULL REFERENCES products(id) ON DELETE CASCADE,
  label      TEXT NOT NULL,
  price_cop  INTEGER NOT NULL CHECK (price_cop >= 0),
  active     INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0,1)),
  position   INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_variants_product ON product_variants(product_id);

CREATE TABLE zones (
  id       INTEGER PRIMARY KEY NOT NULL,
  name     TEXT NOT NULL UNIQUE,
  fee_cop  INTEGER CHECK (fee_cop >= 0),  -- NULL: se confirma por WhatsApp
  active   INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0,1)),
  position INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE TABLE time_slots (
  id       INTEGER PRIMARY KEY NOT NULL,
  label    TEXT NOT NULL,
  capacity INTEGER NOT NULL CHECK (capacity >= 0),
  active   INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0,1)),
  position INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE TABLE blocked_dates (
  date   TEXT PRIMARY KEY NOT NULL,       -- AAAA-MM-DD
  reason TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE TABLE orders (
  id             INTEGER PRIMARY KEY NOT NULL,
  code           TEXT NOT NULL UNIQUE,    -- corto, para hablar por WhatsApp
  token          TEXT NOT NULL UNIQUE,    -- 128 bits, da acceso a la página del pedido
  idem           TEXT NOT NULL UNIQUE,    -- evita pedidos dobles
  status         TEXT NOT NULL DEFAULT 'nuevo'
                 CHECK (status IN ('nuevo','confirmado','pagado','entregado','cancelado')),
  customer_name  TEXT NOT NULL,
  phone          TEXT NOT NULL,
  zone_name      TEXT NOT NULL,
  address        TEXT NOT NULL,
  delivery_date  TEXT NOT NULL,
  slot_id        INTEGER NOT NULL REFERENCES time_slots(id),
  slot_label     TEXT NOT NULL,
  notes          TEXT NOT NULL DEFAULT '',
  subtotal_cop   INTEGER NOT NULL,
  fee_cop        INTEGER,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now'))
) STRICT;
CREATE INDEX idx_orders_slot ON orders(delivery_date, slot_id);

CREATE TABLE order_items (
  id             INTEGER PRIMARY KEY NOT NULL,
  order_id       INTEGER NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
  product_name   TEXT NOT NULL,
  variant_label  TEXT NOT NULL,
  unit_price_cop INTEGER NOT NULL,
  quantity       INTEGER NOT NULL CHECK (quantity BETWEEN 1 AND 20),
  note           TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE INDEX idx_items_order ON order_items(order_id);

CREATE TABLE faqs (
  id       INTEGER PRIMARY KEY NOT NULL,
  question TEXT NOT NULL,
  answer   TEXT NOT NULL,
  active   INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0,1)),
  position INTEGER NOT NULL DEFAULT 0
) STRICT;
