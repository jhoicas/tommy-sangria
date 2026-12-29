# Entrega 2: panel y chatbot

**Spec:** `../specs/2026-12-28-tommy-sangria-design.md`. Todo el panel vive bajo `/admin`.

## Decisiones
- Administradores solo por línea de comandos (`admin crear`, `admin clave`). Sin contraseña por defecto.
- Argon2id (19 MiB, 2 pasadas), con tope de cálculos simultáneos. Usuario inexistente cuesta lo mismo que uno real.
- Sesión: token de 128 bits guardado como SHA-256, vence a las 2 h sin uso o 12 h en total, rota al entrar y al cambiar la clave.
- Los formularios del panel solo se leen con `Fields`, que exige el token CSRF de la sesión.
- Fotos como WebP dentro de SQLite: una sola copia de seguridad y sin rutas de disco.
- Chatbot: coincidencia de palabras sobre preguntas frecuentes y catálogo activo. Sin confianza suficiente, WhatsApp.

## Review Focus
- Palabra desconocida en la pregunta («¿venden cerveza?»): pasa a WhatsApp, no responde otra cosa.
- Imagen falsa, gigante o con metadatos de ubicación: se rechaza o se limpia.
- Sesión vencida a mitad de una edición: vuelve al inicio de sesión sin guardar nada.
- Precio vacío, negativo o con puntos (`45.000`): se interpreta bien o se rechaza.
- Dos opciones de cierre apagadas a la vez: no se permite guardar.
