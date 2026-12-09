use anyhow::{bail, ensure, Context, Result};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};

use super::{is_nonempty_file, SetupProgressPayload};

const STABLE_SERIES: &str = "9.1";
const MIN_FALLBACK_SERIES: (u32, u32) = (8, 1);
const RELEASE_ROOT: &str =
    "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest";
const RELEASE_API: &str =
    "https://api.github.com/repos/FFmpeg-Builds/FFmpeg-Builds/releases/tags/latest";

pub async fn ensure_ffmpeg(app: &AppHandle) -> Result<PathBuf, anyhow::Error> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| anyhow::anyhow!("Failed to get app data dir: {}", e))?;

    let bin_dir = app_data_dir.join("bin");
    let (ffmpeg_name, ffprobe_name) = if cfg!(target_os = "windows") {
        ("ffmpeg.exe", "ffprobe.exe")
    } else {
        ("ffmpeg", "ffprobe")
    };

    let ffmpeg_path = bin_dir.join(ffmpeg_name);
    let version_path = bin_dir.join("ffmpeg.version");

    // A provider rotating its release assets does not invalidate installed tools.
    if installed(&bin_dir) {
        return Ok(ffmpeg_path);
    }

    let target = DownloadTarget::new(std::env::consts::OS, std::env::consts::ARCH)?;
    fs::create_dir_all(&bin_dir)?;
    let staging = tempfile::tempdir_in(&bin_dir)?;
    let _ = app.emit(
        "setup://progress",
        SetupProgressPayload {
            status: "Downloading FFmpeg and ffprobe…".into(),
            progress: 0.0,
        },
    );

    let download = FfmpegDownload {
        app,
        directory: staging.path(),
        ffmpeg_name,
        ffprobe_name,
    };
    let source = match target {
        DownloadTarget::Mac(arch) => {
            let root =
                format!("https://ffmpeg.martin-riedl.de/redirect/latest/macos/{arch}/release");
            for binary in ["ffmpeg", "ffprobe"] {
                download.extract(&format!("{root}/{binary}.zip")).await?;
            }
            root
        }
        DownloadTarget::Archive {
            platform,
            extension,
        } => {
            let preferred = stable_url(STABLE_SERIES, platform, extension);
            if let Err(error) = download.extract(&preferred).await {
                if !super::asset_missing(&error) {
                    return Err(error);
                }
                let fallback = find_stable_fallback(platform, extension)
                    .await
                    .with_context(|| {
                        format!("FFmpeg {STABLE_SERIES} is no longer available for {platform}")
                    })?;
                download.extract(&fallback).await?;
                fallback
            } else {
                preferred
            }
        }
    };
    for name in [ffmpeg_name, ffprobe_name] {
        ensure!(
            is_nonempty_file(&staging.path().join(name)),
            "FFmpeg download did not contain {name}"
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for name in [ffmpeg_name, ffprobe_name] {
            fs::set_permissions(staging.path().join(name), fs::Permissions::from_mode(0o755))?;
        }
    }

    // Clear any marker from a partial older install before replacing its files.
    if version_path.is_file() {
        fs::remove_file(&version_path)?;
    }
    for name in [ffmpeg_name, ffprobe_name] {
        fs::rename(staging.path().join(name), bin_dir.join(name))
            .with_context(|| format!("Could not install {name}"))?;
    }

    tokio::fs::write(&version_path, source).await?;

    let _ = app.emit(
        "setup://progress",
        SetupProgressPayload {
            status: "ffmpeg ready".into(),
            progress: 100.0,
        },
    );

    Ok(ffmpeg_path)
}

enum DownloadTarget {
    Mac(&'static str),
    Archive {
        platform: &'static str,
        extension: &'static str,
    },
}

impl DownloadTarget {
    fn new(os: &str, arch: &str) -> Result<Self> {
        let target = match (os, arch) {
            ("macos", "x86_64") => Self::Mac("amd64"),
            ("macos", "aarch64") => Self::Mac("arm64"),
            ("windows", "x86_64") => Self::Archive {
                platform: "win64",
                extension: "zip",
            },
            ("windows", "aarch64") => Self::Archive {
                platform: "winarm64",
                extension: "zip",
            },
            ("linux", "x86_64") => Self::Archive {
                platform: "linux64",
                extension: "tar.xz",
            },
            ("linux", "aarch64") => Self::Archive {
                platform: "linuxarm64",
                extension: "tar.xz",
            },
            _ => bail!("Unsupported FFmpeg platform: {os}/{arch}"),
        };
        Ok(target)
    }
}

fn stable_url(series: &str, platform: &str, extension: &str) -> String {
    format!("{RELEASE_ROOT}/ffmpeg-n{series}-latest-{platform}-gpl-{series}.{extension}")
}

async fn find_stable_fallback(platform: &str, extension: &str) -> Result<String> {
    #[derive(serde::Deserialize)]
    struct Release {
        assets: Vec<Asset>,
    }

    #[derive(serde::Deserialize)]
    struct Asset {
        name: String,
    }

    let bytes = super::download_client()?
        .get(RELEASE_API)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let release: Release = serde_json::from_slice(&bytes)?;
    select_stable_series(
        release.assets.iter().map(|asset| asset.name.as_str()),
        platform,
        extension,
    )
    .map(|series| stable_url(series, platform, extension))
    .context("No compatible stable FFmpeg archive was found")
}

fn select_stable_series<'a>(
    names: impl Iterator<Item = &'a str>,
    platform: &str,
    extension: &str,
) -> Option<&'a str> {
    let archive_suffix = format!(".{extension}");
    names
        .filter_map(|name| {
            let (series, _) = name.strip_prefix("ffmpeg-n")?.split_once("-latest-")?;
            let (major, minor) = series.split_once('.')?;
            let version = (major.parse::<u32>().ok()?, minor.parse::<u32>().ok()?);
            let expected =
                format!("ffmpeg-n{series}-latest-{platform}-gpl-{series}{archive_suffix}");
            (version >= MIN_FALLBACK_SERIES && series != STABLE_SERIES && name == expected)
                .then_some((version, series))
        })
        .max()
        .map(|(_, series)| series)
}

struct FfmpegDownload<'a> {
    app: &'a AppHandle,
    directory: &'a Path,
    ffmpeg_name: &'a str,
    ffprobe_name: &'a str,
}

impl FfmpegDownload<'_> {
    async fn extract(&self, url: &str) -> Result<()> {
        let bytes =
            super::download_with_progress(self.app, url, "Downloading FFmpeg and ffprobe…").await?;
        if url.ends_with(".zip") {
            extract_zip(
                self.app,
                bytes,
                self.directory,
                self.ffmpeg_name,
                self.ffprobe_name,
            )
        } else {
            extract_tar_xz(bytes, self.directory, self.ffmpeg_name, self.ffprobe_name)
        }
        .with_context(|| format!("Could not extract FFmpeg from {url}"))
    }
}

fn extract_zip(
    app: &AppHandle,
    buffer: Vec<u8>,
    bin_dir: &Path,
    ffmpeg_name: &str,
    ffprobe_name: &str,
) -> Result<(), anyhow::Error> {
    let reader = Cursor::new(buffer);
    let mut archive = zip::ZipArchive::new(reader)?;

    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let file_name = match Path::new(file.name()?.as_ref()).file_name() {
            Some(n) => n.to_string_lossy().to_string(),
            None => continue,
        };

        if file.is_file() && (file_name == ffmpeg_name || file_name == ffprobe_name) {
            let total_extract = file.size();
            let target_path = bin_dir.join(&file_name);
            let mut outfile = fs::File::create(&target_path)?;

            // Track extraction progress
            let mut extracted = 0;
            let mut chunk_buf = [0u8; 8192];
            loop {
                let n = std::io::Read::read(&mut file, &mut chunk_buf)?;
                if n == 0 {
                    break;
                }
                std::io::Write::write_all(&mut outfile, &chunk_buf[..n])?;
                extracted += n as u64;

                let op_percent = if total_extract > 0 {
                    (extracted as f64 / total_extract as f64) * 100.0
                } else {
                    100.0
                };

                let _ = app.emit(
                    "setup://progress",
                    SetupProgressPayload {
                        status: format!("Extracting {}...", file_name),
                        progress: op_percent,
                    },
                );
            }
        }
    }
    Ok(())
}

fn extract_tar_xz(
    buffer: Vec<u8>,
    bin_dir: &Path,
    ffmpeg_name: &str,
    ffprobe_name: &str,
) -> Result<(), anyhow::Error> {
    use tar::Archive;
    use xz2::read::XzDecoder;

    let decoder = XzDecoder::new(Cursor::new(buffer));
    let mut archive = Archive::new(decoder);

    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?;
        let file_name = match path.file_name() {
            Some(n) => n.to_string_lossy().to_string(),
            None => continue,
        };

        if entry.header().entry_type().is_file()
            && (file_name == ffmpeg_name || file_name == ffprobe_name)
        {
            let mut output = fs::File::create(bin_dir.join(&file_name))?;
            std::io::copy(&mut entry, &mut output)?;
        }
    }
    Ok(())
}

fn installed(bin_dir: &Path) -> bool {
    bin_dir.join("ffmpeg.version").is_file()
        && ["ffmpeg", "ffprobe"].into_iter().all(|tool| {
            is_nonempty_file(&bin_dir.join(format!("{tool}{}", std::env::consts::EXE_SUFFIX)))
        })
}

pub fn check_health(app: &AppHandle) -> bool {
    app.path()
        .app_data_dir()
        .is_ok_and(|dir| installed(&dir.join("bin")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_chooses_newest_stable_archive_for_the_exact_target() {
        let assets = [
            "ffmpeg-n8.1-latest-linuxarm64-gpl-8.1.tar.xz",
            "ffmpeg-n9.1-latest-linuxarm64-gpl-9.1.tar.xz",
            "ffmpeg-n10.2-latest-linuxarm64-gpl-10.2.tar.xz",
            "ffmpeg-n10.10-latest-linuxarm64-gpl-10.10.tar.xz",
            "ffmpeg-n11.0-latest-linux64-gpl-11.0.tar.xz",
            "ffmpeg-n12.0-latest-linuxarm64-gpl-shared-12.0.tar.xz",
            "ffmpeg-n13.0-latest-linuxarm64-lgpl-13.0.tar.xz",
            "ffmpeg-master-latest-linuxarm64-gpl.tar.xz",
        ];
        assert_eq!(
            select_stable_series(assets.into_iter(), "linuxarm64", "tar.xz"),
            Some("10.10")
        );
        assert_eq!(
            select_stable_series(assets.into_iter(), "win64", "zip"),
            None
        );
        assert_eq!(
            select_stable_series(
                ["ffmpeg-n8.1-latest-win64-gpl-8.1.zip"].into_iter(),
                "win64",
                "zip",
            ),
            Some("8.1")
        );
    }

    #[test]
    fn partial_install_requires_repair_but_existing_versions_are_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let ffmpeg = dir
            .path()
            .join(format!("ffmpeg{}", std::env::consts::EXE_SUFFIX));
        let ffprobe = dir
            .path()
            .join(format!("ffprobe{}", std::env::consts::EXE_SUFFIX));
        fs::write(dir.path().join("ffmpeg.version"), "9.0.2").unwrap();
        fs::write(ffmpeg, b"binary").unwrap();
        fs::write(&ffprobe, b"").unwrap();
        assert!(!installed(dir.path()));
        fs::write(ffprobe, b"binary").unwrap();
        assert!(installed(dir.path()));
    }
}
