-- Texto propio de cada ciudad para su página de entregas.
ALTER TABLE zones ADD COLUMN intro TEXT NOT NULL DEFAULT '';

-- JPG de 1200 x 630 para la vista previa al compartir el enlace.
ALTER TABLE images ADD COLUMN share BLOB;

-- Fecha del último cambio, para el sitemap.
ALTER TABLE products ADD COLUMN updated_at TEXT NOT NULL DEFAULT '';
UPDATE products SET updated_at = date('now');
CREATE TRIGGER products_new AFTER INSERT ON products BEGIN
  UPDATE products SET updated_at = date('now') WHERE id = NEW.id;
END;
CREATE TRIGGER products_changed AFTER UPDATE OF name, summary, description, image_id, active, category_id ON products BEGIN
  UPDATE products SET updated_at = date('now') WHERE id = NEW.id;
END;
CREATE TRIGGER variants_new AFTER INSERT ON product_variants BEGIN
  UPDATE products SET updated_at = date('now') WHERE id = NEW.product_id;
END;
CREATE TRIGGER variants_changed AFTER UPDATE OF label, price_cop, active ON product_variants BEGIN
  UPDATE products SET updated_at = date('now') WHERE id = NEW.product_id;
END;
CREATE TRIGGER variants_gone AFTER DELETE ON product_variants BEGIN
  UPDATE products SET updated_at = date('now') WHERE id = OLD.product_id;
END;

INSERT INTO content_blocks(key, value) VALUES ('privacy_text',
'Texto provisional. Debe revisarlo y aprobarlo el negocio antes de publicar.
## Qué pedimos y para qué
Al reservar pedimos tu nombre, celular, dirección e indicaciones de entrega. Los usamos solo para preparar, confirmar y entregar tu pedido.
## Con quién los compartimos
Con quien hace la entrega. Si abres WhatsApp desde tu pedido, el resumen viaja por ese servicio y aplican sus condiciones.
## Tus derechos
Según la Ley 1581 de 2012 puedes conocer, corregir o pedir que borremos tus datos. Escríbenos por WhatsApp al número que aparece al final de esta página.
## Qué guarda este sitio en tu dispositivo
Los productos que agregas a tu pedido y una cookie de seguridad para el formulario. Las preguntas del chat no se guardan. No usamos cookies de publicidad ni rastreadores.');
