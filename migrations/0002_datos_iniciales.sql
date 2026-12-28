-- Reales: nombre, WhatsApp, Instagram, trayectoria y ciudades.
-- PROVISIONALES: productos, precios, franjas, cupos y respuestas. Se editan antes de publicar.
INSERT INTO settings(key, value) VALUES
  ('business_name', 'Tommy Sangría'),
  ('instagram', 'tommysangriaa'),
  ('whatsapp', '573153010007'),
  ('close_whatsapp', '1'),
  ('close_transfer', '1'),
  ('breb_key', ''),
  ('breb_holder', ''),
  ('transfer_info', ''),
  ('lead_days', '2'),
  ('horizon_days', '60'),
  ('closed_weekdays', ''),
  ('demo_notice', 'Prototipo: los productos, precios y franjas son de ejemplo.');

INSERT INTO content_blocks(key, value) VALUES
  ('hero_title', 'La sangría que llega a tu celebración'),
  ('hero_text', 'Sangría artesanal, tablas de quesos y regalos personalizados en Cali, Jamundí y Yumbo. Más de 6 años celebrando contigo.'),
  ('sangria_title', 'Elige tu sangría'),
  ('sangria_text', 'Es lo nuestro. Escoge el tamaño y resérvala para el día que la necesites.'),
  ('extras_title', 'Algo para acompañarla'),
  ('how_title', 'Reservar toma tres pasos'),
  ('final_title', '¿Para cuándo la servimos?'),
  ('final_text', 'Entregamos en Cali, Jamundí y Yumbo. Elige el día y la franja, y cierra tu pedido por transferencia o WhatsApp, sin comisiones de pasarela.');

INSERT INTO categories(id, slug, name, intro, position) VALUES
  (1, 'sangria', 'Sangría artesanal', 'Para brindar en casa, en la oficina o en la fiesta.', 1),
  (2, 'tablas', 'Tablas de quesos', 'Listas para poner en el centro de la mesa.', 2),
  (3, 'regalos', 'Regalos personalizados', 'Cuéntanos para quién es y lo preparamos con su nombre.', 3);

INSERT INTO products(id, category_id, slug, name, summary, description, art, alcoholic, personalizable, position) VALUES
  (1, 1, 'sangria-tinta', 'Sangría tinta', 'Vino tinto con fruta.', 'Nuestra sangría de vino tinto con fruta. Sírvela bien fría y con hielo.', 'botella-tinta', 1, 0, 1),
  (2, 1, 'sangria-blanca', 'Sangría blanca', 'Vino blanco con fruta.', 'Sangría de vino blanco con fruta, para tardes de calor. Sírvela bien fría.', 'botella-blanca', 1, 0, 2),
  (3, 1, 'sangria-rosada', 'Sangría rosada', 'Vino rosado con fruta.', 'Sangría de vino rosado con fruta. Sírvela bien fría y con hielo.', 'botella-rosada', 1, 0, 3),
  (4, 2, 'tabla-para-dos', 'Tabla para dos', 'Quesos y acompañantes para una pareja.', 'Una tabla de quesos con acompañantes, pensada para dos personas.', 'tabla', 0, 0, 1),
  (5, 2, 'tabla-para-compartir', 'Tabla para compartir', 'Quesos y acompañantes para el grupo.', 'Una tabla de quesos con acompañantes, pensada para compartir en grupo.', 'tabla-grande', 0, 0, 2),
  (6, 3, 'caja-de-regalo', 'Caja de regalo con sangría', 'Una botella y un mensaje a tu gusto.', 'Una caja con sangría y una tarjeta con el mensaje que nos escribas.', 'caja', 1, 1, 1),
  (7, 3, 'caja-sangria-y-quesos', 'Caja con sangría y quesos', 'Sangría, quesos y tu mensaje.', 'Una caja con sangría, quesos y una tarjeta con el mensaje que nos escribas.', 'caja-grande', 1, 1, 2);

INSERT INTO product_variants(id, product_id, label, price_cop, position) VALUES
  (1, 1, 'Botella de 750 ml', 45000, 1),
  (2, 1, 'Garrafa de 2 litros', 98000, 2),
  (3, 2, 'Botella de 750 ml', 48000, 1),
  (4, 2, 'Garrafa de 2 litros', 105000, 2),
  (5, 3, 'Botella de 750 ml', 48000, 1),
  (6, 3, 'Garrafa de 2 litros', 105000, 2),
  (7, 4, 'Para 2 personas', 65000, 1),
  (8, 5, 'Para 6 personas', 150000, 1),
  (9, 6, 'Caja sencilla', 85000, 1),
  (10, 7, 'Caja completa', 140000, 1);

INSERT INTO zones(id, name, fee_cop, position) VALUES
  (1, 'Cali', NULL, 1), (2, 'Jamundí', NULL, 2), (3, 'Yumbo', NULL, 3);

INSERT INTO time_slots(id, label, capacity, position) VALUES
  (1, '10:00 a. m. a 1:00 p. m.', 5, 1),
  (2, '2:00 p. m. a 5:00 p. m.', 5, 2),
  (3, '5:00 p. m. a 8:00 p. m.', 5, 3);

INSERT INTO faqs(question, answer, position) VALUES
  ('¿En qué zonas entregan?', 'Entregamos en Cali, Jamundí y Yumbo. Si estás en los alrededores, escríbenos por WhatsApp y te confirmamos.', 1),
  ('¿Con cuánta anticipación debo reservar?', 'La página te muestra los días disponibles. Si lo necesitas antes, escríbenos por WhatsApp.', 2),
  ('¿Cómo pago?', 'Por transferencia o directamente por WhatsApp. No cobramos comisión por pagar.', 3),
  ('¿Cuánto cuesta el domicilio?', 'Depende de tu dirección. Te confirmamos el valor por WhatsApp antes de que pagues.', 4),
  ('¿Puedo personalizar un regalo?', 'Sí. Al reservar una caja de regalo puedes escribir el nombre y el mensaje que quieres en la tarjeta.', 5),
  ('¿Venden a menores de edad?', 'No. La venta de bebidas alcohólicas a menores de 18 años está prohibida y podemos pedir un documento al entregar.', 6);
