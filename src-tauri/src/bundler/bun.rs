use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};

use super::{SetupProgressPayload, BUN_VERSION};

pub async fn ensure_bun(app: &AppHandle) -> Result<PathBuf, anyhow::Error> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| anyhow::anyhow!("Failed to get app data dir: {}", e))?;

    let bin_dir = app_data_dir.join("bin");
    let binary_name = if cfg!(target_os = "windows") {
        "bun.exe"
    } else {
        "bun"
    };
    let bun_path = bin_dir.join(binary_name);
    let version_path = bin_dir.join("bun.version");

    let current_version = if version_path.exists() {
        fs::read_to_string(&version_path).ok()
    } else {
        None
    };

    if super::is_nonempty_file(&bun_path) {
        if let Some(v) = current_version {
            if v.trim() == BUN_VERSION {
                return Ok(bun_path);
            }
        }
    }

    let arch = match std::env::consts::ARCH {
        "aarch64" => "aarch64",
        "x86_64" => "x64",
        arch => anyhow::bail!("Unsupported Bun architecture: {arch}"),
    };
    let platform = match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "darwin",
        "linux" => "linux",
        os => anyhow::bail!("Unsupported Bun operating system: {os}"),
    };
    fs::create_dir_all(bin_dir)?;

    let url = format!(
        "https://github.com/oven-sh/bun/releases/download/bun-v{}/bun-{}-{}.zip",
        BUN_VERSION, platform, arch
    );

    download_bun_zip(app, &url, &bun_path, &version_path).await
}

async fn download_bun_zip(
    app: &AppHandle,
    url: &str,
    bun_path: &Path,
    version_path: &Path,
) -> Result<PathBuf, anyhow::Error> {
    let bytes = super::download_with_progress(app, url, "Downloading Bun...").await?;

    let reader = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader)?;

    let mut staging = tempfile::NamedTempFile::new_in(
        bun_path
            .parent()
            .ok_or_else(|| anyhow::anyhow!("Bun path has no parent directory"))?,
    )?;
    let mut found = false;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let name = file.name()?;
        if file.is_file() && Path::new(name.as_ref()).file_name() == bun_path.file_name() {
            let total_extract = file.size();
            let outfile = staging.as_file_mut();

            let mut extracted = 0;
            let mut chunk_buf = [0u8; 8192];
            loop {
                let n = std::io::Read::read(&mut file, &mut chunk_buf)?;
                if n == 0 {
                    break;
                }
                std::io::Write::write_all(outfile, &chunk_buf[..n])?;
                extracted += n as u64;

                let op_percent = (extracted as f64 / total_extract as f64) * 100.0;

                let _ = app.emit(
                    "setup://progress",
                    SetupProgressPayload {
                        status: "Extracting Bun...".into(),
                        progress: op_percent,
                    },
                );
            }
            found = extracted > 0;
            break;
        }
    }

    anyhow::ensure!(found, "Bun archive did not contain the executable");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = staging.as_file().metadata()?.permissions();
        perms.set_mode(0o755);
        staging.as_file().set_permissions(perms)?;
    }

    staging.persist(bun_path)?;
    tokio::fs::write(version_path, BUN_VERSION).await?;

    let _ = app.emit(
        "setup://progress",
        SetupProgressPayload {
            status: "Bun ready".into(),
            progress: 100.0,
        },
    );

    Ok(bun_path.to_path_buf())
}

pub fn check_health(app: &AppHandle) -> bool {
    let app_data_dir = match app.path().app_data_dir() {
        Ok(d) => d,
        Err(_) => return false,
    };
    let bin_dir = app_data_dir.join("bin");
    let binary_name = if cfg!(target_os = "windows") {
        "bun.exe"
    } else {
        "bun"
    };
    let bun_path = bin_dir.join(binary_name);
    let version_path = bin_dir.join("bun.version");

    if !super::is_nonempty_file(&bun_path) || !version_path.exists() {
        return false;
    }

    if let Ok(v) = fs::read_to_string(&version_path) {
        if v.trim() != BUN_VERSION {
            return false;
        }
    } else {
        return false;
    }

    true
}
