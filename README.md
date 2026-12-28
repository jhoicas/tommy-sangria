# Tommy Sangría

Sitio de catálogo y reservas. Un solo programa en Rust (Axum, Maud, SQLite con SQLx).

## Verlo en tu computador

Necesitas [Rust](https://rustup.rs) actualizado (se probó con la versión 1.100) y un compilador de C.

```bash
cargo run --release
```

Abre <http://localhost:8080> (usa `localhost`, no `127.0.0.1`: el formulario verifica el origen).
La base se crea sola en `data/tommy.db`.

## Configuración

| Variable | Por defecto | Uso |
|---|---|---|
| `BASE_URL` | `http://localhost:8080` | Dirección pública. Con `https://` activa HSTS y cookies `__Host-` |
| `BIND` | `127.0.0.1:8080` | Dirección donde escucha |
| `DATABASE_PATH` | `data/tommy.db` | Archivo SQLite |
| `CLIENT_IP_HEADER` | sin definir | Cabecera con la IP real. Definir solo detrás de un proxy que la sobrescriba |
| `INDEXABLE` | `false` | `true` permite aparecer en buscadores. No activar con datos provisionales |

## Pruebas

```bash
cargo test
```

```bash
node tests/navegador.cjs
```

La segunda necesita Playwright y el servidor en marcha.

Si cambias una consulta SQL, ejecuta `cargo sqlx prepare` con `DATABASE_URL` definido y guarda `.sqlx/`.
