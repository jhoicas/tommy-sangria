//! Copia de seguridad en caliente. `VACUUM INTO` toma una foto coherente de la base
//! mientras la página sigue leyendo y escribiendo.

use std::{
    fs::{self, OpenOptions},
    path::{Path, PathBuf},
};

use sqlx::{
    ConnectOptions, Connection,
    sqlite::{SqliteConnectOptions, SqliteConnection},
};

pub async fn run(database: &Path, dir: &Path, keep: usize) -> Result<PathBuf, Box<dyn std::error::Error>> {
    fs::create_dir_all(dir)?;
    let t = time::OffsetDateTime::now_utc();
    let name = format!(
        "tommy-{:04}{:02}{:02}-{:02}{:02}{:02}{:03}.db",
        t.year(), u8::from(t.month()), t.day(), t.hour(), t.minute(), t.second(), t.millisecond()
    );
    let (partial, done) = (dir.join(format!("{name}.parcial")), dir.join(name));
    // Se crea vacía y privada: contiene datos de clientes.
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(&partial)?;

    if let Err(e) = copy(database, &partial).await {
        let _ = fs::remove_file(&partial);
        return Err(e);
    }
    OpenOptions::new().write(true).open(&partial)?.sync_all()?;
    fs::rename(&partial, &done)?;
    prune(dir, keep.max(1))?;
    Ok(done)
}

async fn copy(database: &Path, to: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut db = SqliteConnectOptions::new()
        .filename(database)
        .busy_timeout(std::time::Duration::from_secs(30))
        .connect()
        .await?;
    let target = to.to_str().ok_or("La carpeta de respaldo tiene caracteres no admitidos.")?;
    sqlx::query("VACUUM INTO ?").bind(target).execute(&mut db).await?;
    db.close().await?;

    // Una copia que no abre no sirve: se revisa antes de darla por buena.
    let mut copy: SqliteConnection =
        SqliteConnectOptions::new().filename(to).read_only(true).immutable(true).connect().await?;
    let state: String = sqlx::query_scalar("PRAGMA integrity_check").fetch_one(&mut copy).await?;
    let settings: i64 = sqlx::query_scalar("SELECT count(*) FROM settings").fetch_one(&mut copy).await?;
    copy.close().await?;
    if state != "ok" || settings == 0 {
        return Err(format!("La copia no pasó la revisión: {state}").into());
    }
    Ok(())
}

/// Conserva las más recientes. Solo toca archivos con el nombre que pone este programa.
fn prune(dir: &Path, keep: usize) -> std::io::Result<()> {
    let mut copies: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n.strip_prefix("tommy-").and_then(|n| n.strip_suffix(".db")).is_some_and(|n| {
                    n.len() == 18 && n.bytes().all(|b| b.is_ascii_digit() || b == b'-')
                })
            })
        })
        .collect();
    copies.sort();
    let extra = copies.len().saturating_sub(keep);
    copies.iter().take(extra).try_for_each(fs::remove_file)
}
