use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};

use super::{SetupProgressPayload, YT_DLP_VERSION};

pub async fn ensure_ytdlp(app: &AppHandle) -> Result<PathBuf, anyhow::Error> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| anyhow::anyhow!("Failed to get app data dir: {}", e))?;

    if !app_data_dir.exists() {
        fs::create_dir_all(&app_data_dir)?;
    }

    let bin_dir = app_data_dir.join("bin");
    if !bin_dir.exists() {
        fs::create_dir_all(&bin_dir)?;
    }

    let binary_name = if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    };

    let ytdlp_path = bin_dir.join(binary_name);
    let version_path = bin_dir.join("yt-dlp.version");

    // Check version
    let current_version = if version_path.exists() {
        fs::read_to_string(&version_path).ok()
    } else {
        None
    };

    if super::is_nonempty_file(&ytdlp_path) {
        if let Some(v) = current_version {
            if v.trim() == installed_version() {
                return Ok(ytdlp_path);
            }
        }
    }

    // The official standalone binaries include matching EJS scripts.
    let asset = download_asset(std::env::consts::OS, std::env::consts::ARCH)?;
    let url =
        format!("https://github.com/yt-dlp/yt-dlp/releases/download/{YT_DLP_VERSION}/{asset}");

    let buffer = super::download_with_progress(app, &url, "Downloading yt-dlp...").await?;
    anyhow::ensure!(!buffer.is_empty(), "yt-dlp download was empty");

    let temp_path = ytdlp_path.with_extension("tmp");
    tokio::fs::write(&temp_path, buffer).await?;

    // Make executable on Unix
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&temp_path, fs::Permissions::from_mode(0o755))?;
    }

    tokio::fs::rename(&temp_path, &ytdlp_path).await?;
    tokio::fs::write(&version_path, installed_version()).await?;

    let _ = app.emit(
        "setup://progress",
        SetupProgressPayload {
            status: "yt-dlp ready".into(),
            progress: 50.0,
        },
    );

    Ok(ytdlp_path)
}

pub fn check_health(app: &AppHandle) -> bool {
    let app_data_dir = match app.path().app_data_dir() {
        Ok(d) => d,
        Err(_) => return false,
    };
    let bin_dir = app_data_dir.join("bin");
    let binary_name = if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    };
    let ytdlp_path = bin_dir.join(binary_name);
    let version_path = bin_dir.join("yt-dlp.version");

    if !super::is_nonempty_file(&ytdlp_path) || !version_path.exists() {
        return false;
    }

    if let Ok(v) = fs::read_to_string(&version_path) {
        if v.trim() != installed_version() {
            return false;
        }
    } else {
        return false;
    }

    true
}

fn installed_version() -> String {
    // Older builds used x64 yt-dlp even on ARM64 Windows and Linux.
    if cfg!(all(
        target_arch = "aarch64",
        any(target_os = "linux", target_os = "windows")
    )) {
        format!("{YT_DLP_VERSION}-aarch64")
    } else {
        YT_DLP_VERSION.to_owned()
    }
}

fn download_asset(os: &str, arch: &str) -> anyhow::Result<&'static str> {
    let name = match (os, arch) {
        ("windows", "x86_64") => "yt-dlp.exe",
        ("windows", "aarch64") => "yt-dlp_arm64.exe",
        ("macos", "x86_64" | "aarch64") => "yt-dlp_macos",
        ("linux", "x86_64") => "yt-dlp_linux",
        ("linux", "aarch64") => "yt-dlp_linux_aarch64",
        _ => anyhow::bail!("Unsupported yt-dlp platform: {os}/{arch}"),
    };
    Ok(name)
}
