# Tommy Sangría

Sitio de catálogo y reservas. Un solo programa en Rust (Axum, Maud, SQLite con SQLx).

## Verlo en tu computador

Necesitas [Rust](https://rustup.rs) actualizado (se probó con la versión 1.100) y un compilador de C.

```bash
cargo run --release
```

Abre <http://localhost:8080> (usa `localhost`, no `127.0.0.1`: el formulario verifica el origen).
La base se crea sola en `data/tommy.db`.

## Entrar al panel

Crea tu usuario una sola vez. Te pedirá una contraseña de al menos 12 caracteres:

```bash
cargo run --release -- admin crear tommy
```

Luego abre <http://localhost:8080/admin>. Si la olvidas, cámbiala con `admin clave tommy`; eso también cierra las sesiones abiertas.

La base `data/tommy.db` guarda todo: contenido, fotos y pedidos. Para copiarla sin detener la página:

```bash
cargo run --release -- respaldo respaldos
```

Conserva las últimas 14 copias, o las que digas al final de la orden.

## Publicarla

Sigue [docs/PUBLICAR.md](docs/PUBLICAR.md): servidor Ubuntu, systemd y Caddy con HTTPS automático.

## Configuración

| Variable | Por defecto | Uso |
|---|---|---|
| `BASE_URL` | `http://localhost:8080` | Dirección pública. Con `https://` activa HSTS y cookies `__Host-` |
| `BIND` | `127.0.0.1:8080` | Dirección donde escucha |
| `DATABASE_PATH` | `data/tommy.db` | Archivo SQLite |
| `CLIENT_IP_HEADER` | sin definir | Cabecera donde el proxy pone la IP real. Obligatoria con `https://` |
| `TRUSTED_PROXIES` | `127.0.0.1/32,::1/128` | Direcciones de los proxies propios. La cabecera de cualquier otro origen se ignora |
| `INDEXABLE` | `false` | `true` permite aparecer en buscadores. No activar con datos provisionales |

## Pruebas

```bash
cargo test
```

```bash
node tests/navegador.cjs
```

```bash
CLAVE='...' USUARIO=prueba node tests/navegador-panel.cjs
```

Las dos últimas necesitan Playwright y el servidor en marcha. La del panel cambia datos: úsala con una base de prueba.

Para revisar vulnerabilidades conocidas en las dependencias (`cargo install cargo-audit`):

```bash
cargo audit
```

Si cambias una consulta SQL, ejecuta `cargo sqlx prepare` con `DATABASE_URL` definido y guarda `.sqlx/`.
