# Publicar Tommy Sangría

Una página, un servidor pequeño y un dominio. Caddy pone el HTTPS y lo renueva solo.

¿El servidor ya tiene otras páginas? Salta a [Servidor que ya atiende otras páginas](#servidor-que-ya-atiende-otras-páginas).

## 1. Lo que necesitas

- Un **dominio**, por ejemplo `tudominio.co`.
- Un **servidor (VPS) con Ubuntu 24.04 y 2 GB de memoria**. La página usa menos de 30 MB; el resto es para compilar las actualizaciones. Activa las copias automáticas del proveedor si las ofrece.
- Una **llave SSH** para entrar. Evita entrar con contraseña.

En el panel de tu dominio crea dos registros `A` que apunten a la IP del servidor: `@` y `www`. Si el servidor tiene IPv6, agrega también los `AAAA`. Si usas Cloudflare, déjalos en «Solo DNS» (nube gris).

## 2. Instalar

Entra al servidor (cambia la IP):

```bash
ssh root@TU_IP
```

Descarga el proyecto:

```bash
apt update && apt install -y git && git clone https://github.com/jhoicas/tommy-sangria /opt/tommy-sangria
```

Si el repositorio es privado, GitHub pedirá usuario y un [token de acceso](https://github.com/settings/personal-access-tokens) de solo lectura en lugar de la contraseña.

Instala con tu dominio, sin `https://`:

```bash
bash /opt/tommy-sangria/deploy/instalar.sh tudominio.co
```

La primera vez compila el programa; en un servidor de un núcleo puede pasar de 10 minutos. Al terminar, la página responde en `https://tudominio.co`, pero los buscadores aún no la muestran.

Crea tu usuario del panel. Elige un nombre que no sea fácil de adivinar (evita `admin` o `tommy`):

```bash
tommy admin crear TU_USUARIO
```

## 3. Cargar los datos reales

Entra a `https://tudominio.co/admin` y sigue este orden:

- [ ] **Pagos y WhatsApp:** número, Instagram, llave Bre-B (usa una alfanumérica), titular y formas de cierre.
- [ ] **Entregas:** ciudades, domicilio, franjas, cupos, anticipación y días cerrados. Escribe un texto propio para cada ciudad: es lo que diferencia su página en Google.
- [ ] **Productos:** nombre, descripción, tamaños, precios y foto. Pausa los de ejemplo que no vendas.
- [ ] **Preguntas y chat:** corrige las respuestas y usa «Probar el chat» con preguntas reales de tus clientes.
- [ ] **Textos:** portada y, en «Tratamiento de datos», el texto legal ya revisado. Borra la línea «Texto provisional».
- [ ] **Avisos:** opcional, para promociones con fecha.
- [ ] Haz un **pedido de prueba** desde tu celular, ábrelo en WhatsApp y cancélalo en el panel.
- [ ] Al final, en **Pagos y WhatsApp**, borra el «Aviso en la franja naranja».

El buscador, los asistentes de IA (`/llms.txt`) y los datos de Google se actualizan solos con lo que guardes.

## 4. Abrir a los buscadores

Solo cuando todo lo anterior sea real:

```bash
tommy publicar
```

Luego:

1. En [Google Search Console](https://search.google.com/search-console) agrega el dominio, verifícalo por DNS y envía `https://tudominio.co/sitemap.xml`.
2. Crea o actualiza tu **Perfil de Empresa en Google** como negocio con zona de servicio (Cali, Jamundí, Yumbo), con el mismo nombre, teléfono y dirección web. Para búsquedas locales pesa más que cualquier etiqueta de la página.
3. Pon el enlace en la biografía de Instagram.

## Servidor que ya atiende otras páginas

Si otro programa ya usa los puertos 80 y 443, instala en modo compartido. La página queda en un puerto interno (el primero libre desde 8081) y el instalador **no toca** el proxy, los certificados ni el cortafuegos.

1. Crea en el DNS un registro `A` del subdominio hacia la IP del servidor.

2. Mira qué programa atiende las páginas:

```bash
ss -ltnp | grep -E ':(80|443|808[0-9]) '
```

3. Descarga e instala. Para elegir el puerto, escríbelo después de `--compartido`:

```bash
git clone https://github.com/jhoicas/tommy-sangria /opt/tommy-sangria
```

```bash
bash /opt/tommy-sangria/deploy/instalar.sh prueba.tudominio.co --compartido
```

4. Agrega el bloque según el programa del paso 2. `tommy proxy` solo lo muestra, ya con tu dominio y tu puerto.

**Nginx** (crea un archivo nuevo):

```bash
tommy proxy nginx > /etc/nginx/sites-available/tommy-sangria
```

```bash
ln -s ../sites-available/tommy-sangria /etc/nginx/sites-enabled/tommy-sangria
```

```bash
nginx -t && systemctl reload nginx
```

```bash
certbot --nginx --redirect -d prueba.tudominio.co
```

Si `nginx -t` da error, borra `/etc/nginx/sites-enabled/tommy-sangria`: los demás sitios siguen funcionando porque no se recargó nada.

**Apache** (crea un archivo nuevo):

```bash
tommy proxy apache > /etc/apache2/sites-available/tommy-sangria.conf
```

```bash
a2enmod proxy proxy_http && a2ensite tommy-sangria
```

```bash
apache2ctl configtest && systemctl reload apache2
```

```bash
certbot --apache --redirect -d prueba.tudominio.co
```

**Caddy** (agrega al final del archivo existente y guarda una copia; ejecútalo una sola vez):

```bash
cp -p /etc/caddy/Caddyfile /etc/caddy/Caddyfile.antes-de-tommy && tommy proxy caddy >> /etc/caddy/Caddyfile
```

```bash
caddy validate --config /etc/caddy/Caddyfile && systemctl reload caddy
```

**Docker:** si el 80 y el 443 son de un contenedor (`docker-proxy`), el instalador se detiene sin cambiar nada: un contenedor no alcanza el `127.0.0.1` del servidor.

5. Comprueba:

```bash
curl -sI https://prueba.tudominio.co | head -1; tommy estado | tail -1
```

`tommy actualizar`, `tommy publicar` y el respaldo diario funcionan igual. `tommy dominio` cambia la página, pero el bloque del dominio nuevo lo agregas tú repitiendo el paso 4. En este modo, los parches del sistema y del proxy siguen a cargo de quien administra el servidor.

Los límites contra abusos usan la última IP de `X-Forwarded-For` que no sea de un proxy propio. Si el dominio pasa por Cloudflare (nube naranja), agrega sus rangos a `TRUSTED_PROXIES` en `/etc/tommy/tommy.env` y reinicia con `systemctl restart tommy`. Con Caddy, agrega además `trusted_proxies`, como se explica al final.

## Probar primero en un subdominio y cambiar después

Instala con el subdominio de pruebas (paso 2). La página empieza siempre en **modo pruebas**: `robots.txt` bloquea todo y cada respuesta lleva `X-Robots-Tag: noindex, nofollow`.

Cuando compres el dominio definitivo, apunta su registro `A` al mismo servidor y ejecuta:

```bash
tommy dominio tudominio.co
```

Eso cambia de una vez el certificado, las direcciones canónicas, Open Graph, el sitemap y `/llms.txt`. Los pedidos, fotos, textos y usuarios se conservan; solo hay que volver a entrar al panel. El subdominio de pruebas deja de responder.

Cancela los pedidos de prueba en el panel, revisa la lista del paso 3 y publica:

```bash
tommy publicar
```

Para volver a ocultarla: `tommy pruebas`.

## 5. Mantenimiento

| Qué | Cómo |
|---|---|
| Ver estado, dominio y modo | `tommy estado` |
| Actualizar programa, dependencias y Caddy (una vez al mes) | `tommy actualizar` |
| Hacer una copia ahora | `tommy respaldo` |
| Volver a una copia | `tommy restaurar /var/lib/tommy/respaldos/tommy-....db` |
| Olvidaste la contraseña | `tommy admin clave TU_USUARIO` |
| Ver errores | `journalctl -u tommy -n 50` |

Ubuntu instala solo sus parches de seguridad. Si una actualización no arranca, el instalador vuelve a la versión anterior con sus datos.

**Contraseña:** también se cambia en el panel, en «Mi cuenta». Con cualquiera de los dos métodos se cierran las sesiones abiertas. Después de 10 intentos fallidos con el mismo usuario hay que esperar un minuto por intento.

**Copias:** se hacen solas cada día a las 3:40 a. m. sin detener la página, y se guardan las últimas 14. Viven en el mismo servidor: descarga una a tu computador cada semana, desde tu computador:

```bash
scp "root@TU_IP:/var/lib/tommy/respaldos/tommy-*.db" .
```

Tienen datos de clientes: no las subas a GitHub ni las compartas.

## Si más adelante activas el proxy de Cloudflare (nube naranja)

Caddy dejaría de ver la IP de cada visitante y los límites contra abusos los tratarían como uno solo. Antes de activarlo:

1. En `/etc/caddy/Caddyfile`, dentro de `servers {`, agrega `trusted_proxies static` seguido de los rangos de [cloudflare.com/ips](https://www.cloudflare.com/ips/).
2. En `/etc/tommy/tommy.env`, agrega esos mismos rangos a `TRUSTED_PROXIES`, separados por comas.
3. Reinicia: `systemctl reload caddy && systemctl restart tommy`.

`tommy actualizar` vuelve a escribir el Caddyfile: repite el paso 1 después de actualizar.
