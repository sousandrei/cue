use anyhow::Context;
use serde::Serialize;
use std::{path::Path, time::Duration};
use tauri::AppHandle;

pub mod bun;
pub mod ffmpeg;
pub mod ytdlp;

const YT_DLP_VERSION: &str = "2026.10.26";
const BUN_VERSION: &str = "1.4.4";
static INSTALL_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub fn check_bundler_health(app: &AppHandle) -> bool {
    ytdlp::check_health(app) && ffmpeg::check_health(app) && bun::check_health(app)
}

pub async fn ensure_tools(app: &AppHandle) -> anyhow::Result<()> {
    let _guard = INSTALL_LOCK.lock().await;
    ytdlp::ensure_ytdlp(app)
        .await
        .context("Could not install yt-dlp")?;
    ffmpeg::ensure_ffmpeg(app)
        .await
        .context("Could not install FFmpeg")?;
    bun::ensure_bun(app)
        .await
        .context("Could not install Bun")?;
    Ok(())
}

fn is_nonempty_file(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0)
}

fn download_client() -> anyhow::Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(concat!("Cue/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .build()?)
}

fn asset_missing(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<reqwest::Error>()
        .and_then(reqwest::Error::status)
        .is_some_and(|status| {
            matches!(
                status,
                reqwest::StatusCode::NOT_FOUND | reqwest::StatusCode::GONE
            )
        })
}

#[derive(Clone, Serialize)]
pub struct SetupProgressPayload {
    pub status: String,
    pub progress: f64,
}

pub async fn download_with_progress(
    app: &AppHandle,
    url: &str,
    status_prefix: &str,
) -> Result<Vec<u8>, anyhow::Error> {
    use tauri::Emitter;

    let mut res = download_client()?
        .get(url)
        .send()
        .await?
        .error_for_status()
        .with_context(|| format!("Download failed: {url}"))?;

    let total_size = res.content_length().unwrap_or_default();
    let mut buffer = Vec::with_capacity(total_size as usize);

    while let Some(chunk) = res.chunk().await? {
        buffer.extend_from_slice(&chunk);
        let op_percent = if total_size > 0 {
            (buffer.len() as f64 / total_size as f64 * 100.0).min(100.0)
        } else {
            0.0
        };

        let _ = app.emit(
            "setup://progress",
            SetupProgressPayload {
                status: status_prefix.to_string(),
                progress: op_percent,
            },
        );
    }

    Ok(buffer)
}
