#!/usr/bin/env bash
# Instala o actualiza la página en Ubuntu 24.04. Se puede repetir sin perder datos.
#   Primera vez:  bash deploy/instalar.sh midominio.co
#   Si el servidor ya atiende otras páginas (no toca su proxy ni el cortafuegos):
#                 bash deploy/instalar.sh midominio.co --compartido [puerto]
#   Después:      tommy actualizar
set -euo pipefail

SRC=$(cd "$(dirname "$0")/.." && pwd)
LIB=/usr/local/lib/tommy
ENV=/etc/tommy/tommy.env
DATA=/var/lib/tommy
BUILD=/var/lib/tommy-build
say() { printf '\n== %s\n' "$*"; }

[ "$(id -u)" = 0 ] || { echo "Ejecuta con sudo." >&2; exit 1; }
domain=${1:-}
shared=
port=8080
if [ -f "$ENV" ]; then
  port=$(sed -n 's/^BIND=.*://p' "$ENV")
  if grep -q '^COMPARTIDO=1' "$ENV"; then shared=1; fi
fi
if [ "${2:-}" = --compartido ]; then
  if [ -f "$ENV" ] && [ -z "$shared" ]; then
    echo "La página ya está instalada aquí con su propio Caddy: no se puede pasar a --compartido. No se cambió nada." >&2
    exit 1
  fi
  [ -n "$shared" ] || port=
  shared=1
  port=${3:-$port}
  if [ -n "$port" ] && ! { [[ "$port" =~ ^[1-9][0-9]{3,4}$ ]] && [ "$port" -ge 1024 ] && [ "$port" -le 65535 ]; }; then
    echo "El puerto debe ser un número entre 1024 y 65535." >&2
    exit 1
  fi
elif [ -n "${2:-}" ]; then
  echo "Opción desconocida: $2. Uso: bash deploy/instalar.sh midominio.co [--compartido [puerto]]" >&2
  exit 1
fi
if [ -z "$domain" ] && [ -f "$ENV" ]; then
  domain=$(sed -n 's#^BASE_URL=https://##p' "$ENV")
fi
[[ "$domain" =~ ^([a-z0-9]([a-z0-9-]*[a-z0-9])?\.)+[a-z]{2,}$ ]] || {
  echo "Escribe el dominio en minúsculas y sin https://, por ejemplo: bash deploy/instalar.sh midominio.co" >&2
  exit 1
}

# Si el servidor ya atiende otra página, se detiene antes de tocar nada.
owner() { ss -ltnpH "sport = :$1" | sed -n 's/.*users:(("\([^"]*\)".*/\1/p' | sort -u; }
if [ -n "$shared" ] && [ -z "$port" ]; then
  for port in $(seq 8081 8099) ""; do
    [ -n "$port" ] && [ -z "$(ss -ltnH "sport = :$port")" ] && break
  done
  [ -n "$port" ] || { echo "No hay puertos libres entre 8081 y 8099: indica uno después de --compartido." >&2; exit 1; }
fi
checks="80:caddy 443:caddy $port:tommy-sangria"
[ -z "$shared" ] || checks="$port:tommy-sangria"
for check in $checks; do
  used=$(owner "${check%%:*}")
  if [ -n "$used" ] && [ "$used" != "${check#*:}" ]; then
    echo "El puerto ${check%%:*} ya lo usa «$used». No se cambió nada." >&2
    if [ -n "$shared" ]; then
      echo "Indica otro puerto después de --compartido." >&2
    else
      echo "Si el servidor ya atiende otras páginas: bash deploy/instalar.sh $domain --compartido" >&2
    fi
    exit 1
  fi
done
front=$(owner 443)
[ -n "$front" ] || front=$(owner 80)
if [ -n "$shared" ] && [ "$front" = docker-proxy ]; then
  echo "Los puertos 80 y 443 los atiende un contenedor de Docker, que no alcanza 127.0.0.1 de este servidor. Este modo no lo cubre. No se cambió nada." >&2
  exit 1
fi
if [ -z "$shared" ] && [ -f /etc/caddy/Caddyfile ] && ! grep -q 'deploy/instalar.sh' /etc/caddy/Caddyfile; then
  # Solo se reemplaza el archivo de fábrica del paquete.
  if ! dpkg-query -W -f='${Conffiles}' caddy 2>/dev/null | grep -q "/etc/caddy/Caddyfile $(md5sum </etc/caddy/Caddyfile | cut -d' ' -f1)"; then
    echo "Caddy ya atiende otra página en este servidor (/etc/caddy/Caddyfile). No se cambió nada." >&2
    exit 1
  fi
fi

say "Programas del sistema"
export DEBIAN_FRONTEND=noninteractive
if [ -n "$shared" ]; then
  # Solo agrega lo que falte para compilar: no actualiza, no quita y no reinicia nada de los demás sitios.
  export NEEDRESTART_SUSPEND=1
  dpkg -s build-essential ca-certificates curl git >/dev/null 2>&1 || {
    apt-get update -qq
    apt-get install -y -qq --no-upgrade --no-remove build-essential ca-certificates curl git >/dev/null
  }
else
  apt-get update -qq
  apt-get install -y -qq build-essential ca-certificates curl git gnupg rustup ufw unattended-upgrades >/dev/null
  if [ ! -f /etc/apt/sources.list.d/caddy-stable.list ] && [ -z "${CADDY_DE_UBUNTU:-}" ]; then
    # Repositorio oficial de Caddy: la versión de Ubuntu es antigua.
    curl -fsSL https://dl.cloudsmith.io/public/caddy/stable/gpg.key | gpg --dearmor --yes -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
    curl -fsSL https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt -o /etc/apt/sources.list.d/caddy-stable.list
    chmod o+r /usr/share/keyrings/caddy-stable-archive-keyring.gpg /etc/apt/sources.list.d/caddy-stable.list
    apt-get update -qq
  fi
  apt-get install -y -qq caddy >/dev/null
fi

if [ "$(awk '/MemTotal/ {print $2}' /proc/meminfo)" -lt 3000000 ] && [ "$(swapon --noheadings | wc -l)" = 0 ]; then
  say "Memoria de intercambio (el servidor es pequeño y compilar la necesita)"
  fallocate -l 2G /swapfile && chmod 600 /swapfile && mkswap /swapfile >/dev/null && swapon /swapfile
  grep -q '^/swapfile ' /etc/fstab || echo '/swapfile none swap sw 0 0' >>/etc/fstab
fi

say "Compilar (la primera vez tarda varios minutos)"
id tommy >/dev/null 2>&1 || useradd --system --home-dir "$DATA" --shell /usr/sbin/nologin tommy
# Compila otro usuario sin privilegios: ni las dependencias ni la página corren como root.
id tommy-build >/dev/null 2>&1 || useradd --system --create-home --home-dir "$BUILD" --shell /usr/sbin/nologin tommy-build
(
  cd "$SRC"
  as_build() { runuser -u tommy-build -- env HOME="$BUILD" CARGO_HOME="$BUILD/.cargo" RUSTUP_HOME="$BUILD/.rustup" PATH="$BUILD/.cargo/bin:$PATH" CARGO_TARGET_DIR="$BUILD/target" SQLX_OFFLINE=true "$@"; }
  if [ -n "$shared" ]; then
    # Más lento, pero sin quitarles procesador ni memoria a los demás sitios.
    renice -n 19 -p "$BASHPID" >/dev/null
    export CARGO_BUILD_JOBS=1
    # Rust queda en la carpeta de compilación, aparte del que ya use el servidor.
    if [ ! -x "$BUILD/.cargo/bin/rustup" ]; then
      curl --proto '=https' --tlsv1.2 -fsSL https://static.rust-lang.org/rustup/rustup-init.sh |
        as_build env RUSTUP_INIT_SKIP_PATH_CHECK=yes sh -s -- -y -q --profile minimal --default-toolchain stable --no-modify-path
    fi
  fi
  as_build rustup toolchain install stable --profile minimal
  as_build cargo +stable build --release --locked
)

say "Instalar"
install -d -m 755 "$LIB" /etc/tommy
if [ ! -f "$ENV" ]; then
  cat >"$ENV" <<CONF
BASE_URL=https://$domain
BIND=127.0.0.1:$port
DATABASE_PATH=$DATA/tommy.db
CLIENT_IP_HEADER=x-forwarded-for
TRUSTED_PROXIES=127.0.0.1/32,::1/128
INDEXABLE=false
CONF
  [ -z "$shared" ] || echo COMPARTIDO=1 >>"$ENV"
fi
[ -z "$shared" ] || sed -i "s#^BIND=.*#BIND=127.0.0.1:$port#" "$ENV"
sed -i "s#^BASE_URL=.*#BASE_URL=https://$domain#" "$ENV"
chown root:tommy "$ENV"
chmod 640 "$ENV"

install -m 755 "$SRC/deploy/tommy" /usr/local/bin/tommy
install -m 644 "$SRC"/deploy/tommy.service "$SRC"/deploy/tommy-respaldo.{service,timer} /etc/systemd/system/

install -m 644 "$SRC/deploy/Caddyfile" "$LIB/Caddyfile"
install -d -m 755 "$LIB/proxy"
install -m 644 "$SRC"/deploy/proxy/*.conf "$LIB/proxy/"
if [ -z "$shared" ]; then
  tommy _caddy "$domain"

  say "Cortafuegos y actualizaciones automáticas de seguridad"
  ssh_port=$(sshd -T 2>/dev/null | awk '/^port / {print $2; exit}' || true)
  ufw allow "${ssh_port:-22}/tcp" >/dev/null
  ufw allow 80/tcp >/dev/null
  ufw allow 443 >/dev/null
  # Si el cortafuegos estaba apagado y hay otros servicios abiertos, activarlo los dejaría sin conexión.
  others=$(ss -ltnH | awk '{print $4}' | grep -vE '^(127\.|\[::1\])' | sed 's/.*://' | sort -un | grep -vxE "${ssh_port:-22}|80|443" | paste -sd' ' || true)
  if ufw status | grep -q '^Status: active' || [ -z "$others" ]; then
    ufw --force enable >/dev/null
  else
    echo "Aviso: no activé el cortafuegos porque hay otros servicios abiertos (puertos $others)."
  fi
  printf 'APT::Periodic::Update-Package-Lists "1";\nAPT::Periodic::Unattended-Upgrade "1";\n' >/etc/apt/apt.conf.d/20auto-upgrades
fi

say "Arrancar"
systemctl daemon-reload
systemctl enable -q tommy tommy-respaldo.timer
[ -n "$shared" ] || systemctl enable -q caddy
copy=
if [ -f "$DATA/tommy.db" ] && [ -x "$LIB/tommy-sangria" ]; then
  # La copia se toma con la página detenida (Caddy hace esperar a los visitantes): si hay que volver
  # atrás, no se pierde ningún pedido.
  systemctl stop tommy
  tommy respaldo "$DATA/antes-de-actualizar" 3 || { systemctl start tommy; echo "No se pudo hacer la copia previa: no se actualizó nada." >&2; exit 1; }
  copy=$(find "$DATA/antes-de-actualizar" -name 'tommy-*.db' | sort | tail -1)
  cp -p "$LIB/tommy-sangria" "$LIB/tommy-sangria.anterior"
fi
install -m 755 "$BUILD/target/release/tommy-sangria" "$LIB/tommy-sangria.nuevo"
mv -f "$LIB/tommy-sangria.nuevo" "$LIB/tommy-sangria"
systemctl restart tommy
systemctl start tommy-respaldo.timer
if ! tommy estado >/dev/null 2>&1; then
  echo "La versión nueva no arrancó:" >&2
  journalctl -u tommy -n 20 --no-pager >&2 || true
  if [ -n "$copy" ]; then
    echo "Vuelvo a la versión anterior con sus datos." >&2
    systemctl stop tommy
    mv -f "$LIB/tommy-sangria.anterior" "$LIB/tommy-sangria"
    rm -f "$DATA/tommy.db-wal" "$DATA/tommy.db-shm"
    install -o tommy -g tommy -m 600 "$copy" "$DATA/tommy.db"
    systemctl reset-failed tommy
    systemctl start tommy
    tommy estado | tail -1 >&2
  fi
  exit 1
fi
if [ -z "$shared" ]; then
  systemctl reload-or-restart caddy
  say "Listo: https://$domain"
else
  say "Listo: la página responde en 127.0.0.1:$port"
  echo "No se tocó el proxy (puertos 80 y 443: ${front:-nadie los usa}). El bloque para https://$domain sale con:"
  echo "  tommy proxy nginx | caddy | apache"
  echo "Los pasos están en docs/PUBLICAR.md, «Servidor que ya atiende otras páginas»."
fi
grep -q '^INDEXABLE=true' "$ENV" || echo "Modo pruebas: oculta a los buscadores. Cuando los datos sean reales: tommy publicar"
echo "Si aún no tienes usuario del panel: tommy admin crear <usuario>"
