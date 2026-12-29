CREATE TABLE admins (
  id            INTEGER PRIMARY KEY NOT NULL,
  username      TEXT NOT NULL UNIQUE,
  password_hash TEXT NOT NULL,
  created_at    INTEGER NOT NULL
) STRICT;

CREATE TABLE sessions (
  token_hash TEXT PRIMARY KEY NOT NULL,   -- SHA-256: una copia de la base no permite entrar
  admin_id   INTEGER NOT NULL REFERENCES admins(id) ON DELETE CASCADE,
  csrf       TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  last_seen  INTEGER NOT NULL
) STRICT;

CREATE TABLE audit_log (
  id         INTEGER PRIMARY KEY NOT NULL,
  username   TEXT NOT NULL,
  action     TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now'))
) STRICT;

CREATE TABLE images (
  id     TEXT PRIMARY KEY NOT NULL,       -- aleatorio, forma parte de la dirección pública
  width  INTEGER NOT NULL,
  height INTEGER NOT NULL,
  small  BLOB NOT NULL,
  large  BLOB NOT NULL
) STRICT;

ALTER TABLE products ADD COLUMN image_id TEXT REFERENCES images(id) ON DELETE SET NULL;

CREATE TABLE banners (
  id         INTEGER PRIMARY KEY NOT NULL,
  title      TEXT NOT NULL,
  body       TEXT NOT NULL,
  link_label TEXT NOT NULL,
  link_path  TEXT NOT NULL,               -- solo rutas internas
  starts_on  TEXT NOT NULL DEFAULT '',
  ends_on    TEXT NOT NULL DEFAULT '',
  active     INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0,1))
) STRICT;

ALTER TABLE faqs ADD COLUMN keywords TEXT NOT NULL DEFAULT '';
ALTER TABLE faqs ADD COLUMN on_home INTEGER NOT NULL DEFAULT 1 CHECK (on_home IN (0,1));

UPDATE faqs SET keywords = 'cobertura ciudades barrios llegan envían cali jamundí yumbo alrededores' WHERE id = 1;
UPDATE faqs SET keywords = 'tiempo antelación hoy mañana urgente mismo día cuándo pedir' WHERE id = 2;
UPDATE faqs SET keywords = 'pagar métodos medios pago nequi daviplata bre-b breb transferencia tarjeta efectivo' WHERE id = 3;
UPDATE faqs SET keywords = 'costo valor precio envío domicilios entrega vale' WHERE id = 4;
UPDATE faqs SET keywords = 'personalizados nombre mensaje tarjeta regalos cumpleaños detalle' WHERE id = 5;
UPDATE faqs SET keywords = 'edad menor 18 años documento cédula alcohol' WHERE id = 6;

INSERT INTO settings(key, value) VALUES ('chat_enabled', '1');
INSERT INTO content_blocks(key, value) VALUES
  ('chat_greeting', 'Hola. Pregúntame por entregas, pagos, reservas o productos.');
