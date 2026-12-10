use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use axum::Router;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
};
use rmcp::{schemars, tool, tool_handler, tool_router, ServerHandler};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::db::{entities::Song, Database, DbState};
use crate::download::{self, DownloadManager};

const ADDRESS: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 3217);

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let listener = match tokio::net::TcpListener::bind(ADDRESS).await {
            Ok(listener) => listener,
            Err(error) => {
                eprintln!("Could not start Cue MCP on {ADDRESS}: {error}");
                return;
            }
        };
        let router = router(move || Ok(CueMcp::new(app.clone())));
        if let Err(error) = axum::serve(listener, router).await {
            eprintln!("Cue MCP stopped: {error}");
        }
    });
}

fn router<S: ServerHandler + Send + Sync + 'static>(
    factory: impl Fn() -> std::io::Result<S> + Send + Sync + 'static,
) -> Router {
    let config = StreamableHttpServerConfig::default()
        .with_allowed_hosts(["127.0.0.1", "localhost"])
        .enforce_origin_validation()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_max_request_body_bytes(64 * 1024);
    let service = StreamableHttpService::new(
        factory,
        std::sync::Arc::new(LocalSessionManager::default()),
        config,
    );
    Router::new().route_service("/mcp", service)
}

#[derive(Clone)]
struct CueMcp {
    app: AppHandle,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct FindTracks {
    /// Text in a track title, artist, album, or tag. Omit to browse the library.
    query: Option<String>,
    /// Items per page (1–100, default 25).
    limit: Option<u32>,
    /// Offset returned by the previous page.
    offset: Option<u32>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct TrackId {
    /// Exact track ID returned by find_tracks or download_track.
    id: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct TrackTag {
    /// Exact track ID returned by find_tracks.
    id: String,
    /// One case-sensitive tag, without a comma.
    tag: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct EditTrack {
    /// Exact track ID returned by find_tracks.
    id: String,
    title: Option<String>,
    artist: Option<String>,
    /// Send an empty string to clear the album.
    album: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct DeleteTrack {
    /// Exact track ID returned by find_tracks.
    id: String,
    /// Set to true only after the user confirms this track and its audio file should be deleted.
    confirm: bool,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct DownloadTrack {
    /// HTTP or HTTPS link to one track on a site supported by Cue.
    url: String,
}

#[derive(Serialize, schemars::JsonSchema)]
struct Track {
    id: String,
    title: String,
    artist: String,
    album: Option<String>,
    tags: Vec<String>,
}

impl From<Song> for Track {
    fn from(song: Song) -> Self {
        Self {
            id: song.id,
            title: song.title,
            artist: song.artist,
            album: song.album,
            tags: song
                .tags
                .as_deref()
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|tag| !tag.is_empty())
                .map(str::to_owned)
                .collect(),
        }
    }
}

#[derive(Serialize, schemars::JsonSchema)]
struct TrackPage {
    tracks: Vec<Track>,
    next_offset: Option<u32>,
}

#[derive(Serialize, schemars::JsonSchema)]
struct DownloadStatus {
    id: String,
    status: String,
    progress: f64,
}

#[derive(Serialize, schemars::JsonSchema)]
struct DeletedTrack {
    id: String,
}

#[tool_router]
impl CueMcp {
    fn new(app: AppHandle) -> Self {
        Self { app }
    }

    fn db(&self) -> Result<Database, String> {
        self.app
            .state::<DbState>()
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "Complete Cue setup before using the library".into())
    }

    #[tool(
        description = "Find Cue tracks and their IDs. Use the IDs for edits or deletion.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn find_tracks(
        &self,
        Parameters(input): Parameters<FindTracks>,
    ) -> Result<Json<TrackPage>, String> {
        let limit = input.limit.unwrap_or(25).clamp(1, 100);
        let offset = input.offset.unwrap_or_default();
        let mut songs = self
            .db()?
            .find_tracks(
                input.query.as_deref().unwrap_or_default().trim(),
                limit + 1,
                offset,
            )
            .await
            .map_err(library_error)?;
        let next_offset = if songs.len() > limit as usize {
            songs.pop();
            offset.checked_add(limit)
        } else {
            None
        };
        Ok(Json(TrackPage {
            tracks: songs.into_iter().map(Track::from).collect(),
            next_offset,
        }))
    }

    #[tool(
        description = "Add one tag to a track. Adding the same tag again has no effect.",
        annotations(
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn add_tag(
        &self,
        Parameters(input): Parameters<TrackTag>,
    ) -> Result<Json<Track>, String> {
        self.change_tag(input, true).await
    }

    #[tool(
        description = "Remove one tag from a track.",
        annotations(
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn remove_tag(
        &self,
        Parameters(input): Parameters<TrackTag>,
    ) -> Result<Json<Track>, String> {
        self.change_tag(input, false).await
    }

    async fn change_tag(&self, input: TrackTag, add: bool) -> Result<Json<Track>, String> {
        let tag = input.tag.trim();
        if tag.is_empty() || tag.contains(',') {
            return Err("Supply one nonempty tag without a comma".into());
        }
        let song = self
            .db()?
            .change_song_tag(&input.id, tag, add)
            .await
            .map_err(library_error)?;
        let _ = self.app.emit("library://updated", ());
        Ok(Json(song.into()))
    }

    #[tool(
        description = "Edit a track's title, artist, or album in the Cue collection. Omitted fields keep their values.",
        annotations(
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn edit_track_metadata(
        &self,
        Parameters(input): Parameters<EditTrack>,
    ) -> Result<Json<Track>, String> {
        let title = input.title.as_deref().map(str::trim);
        let artist = input.artist.as_deref().map(str::trim);
        let album = input.album.as_deref().map(str::trim);
        if title == Some("") || artist == Some("") {
            return Err("Title and artist must not be empty".into());
        }
        if title.is_none() && artist.is_none() && album.is_none() {
            return Err("Provide a title, artist, or album".into());
        }
        let song = self
            .db()?
            .edit_song_metadata(&input.id, title, artist, album)
            .await
            .map_err(library_error)?;
        let _ = self.app.emit("library://updated", ());
        Ok(Json(song.into()))
    }

    #[tool(
        description = "Permanently delete a Cue track and its audio file. Ask the user to confirm this specific track first.",
        annotations(destructive_hint = true, open_world_hint = false)
    )]
    async fn delete_track(
        &self,
        Parameters(input): Parameters<DeleteTrack>,
    ) -> Result<Json<DeletedTrack>, String> {
        if !input.confirm {
            return Err("Confirm deletion of this track and its audio file first".into());
        }
        let app = self.app.clone();
        let id = input.id.clone();
        // Finish the library change if the client disconnects after confirming.
        tokio::spawn(
            async move { crate::commands::remove_song(app.state(), id, app.clone()).await },
        )
        .await
        .map_err(|_| "Could not finish deleting the track")??;
        Ok(Json(DeletedTrack { id: input.id }))
    }

    #[tool(
        description = "Queue one track for download in Cue. Use download_status to check progress.",
        annotations(destructive_hint = false, open_world_hint = true)
    )]
    async fn download_track(
        &self,
        Parameters(input): Parameters<DownloadTrack>,
    ) -> Result<Json<DownloadStatus>, String> {
        let db = self.db()?;
        let url = track_url(&input.url)?;
        let metadata = tokio::time::timeout(
            Duration::from_secs(30),
            download::get_track_metadata(self.app.clone(), url.into()),
        )
        .await
        .map_err(|_| "Timed out while looking up the track")??;
        if metadata.id == "unknown" || metadata.id.is_empty() {
            return Err("Cue could not identify this track".into());
        }
        let manager = self.app.state::<DownloadManager>();
        let _operation = manager.library_operation.lock().await;
        if db
            .get_song_by_id(&metadata.id)
            .await
            .map_err(library_error)?
            .is_some()
        {
            return Err(format!("Track is already in Cue (ID: {})", metadata.id));
        }
        let id = metadata.id.clone();
        let url = track_url(&metadata.url)?;
        crate::commands::queue_track(&self.app, &manager, url.into(), id.clone(), metadata)?;
        self.download_status(Parameters(TrackId { id })).await
    }

    #[tool(
        description = "Check the status and percent complete of a Cue download.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn download_status(
        &self,
        Parameters(input): Parameters<TrackId>,
    ) -> Result<Json<DownloadStatus>, String> {
        let job = self
            .app
            .state::<DownloadManager>()
            .get_job(&input.id)
            .ok_or("Download not found in the current queue or history")?;
        Ok(Json(DownloadStatus {
            id: job.id,
            status: job.status,
            progress: job.progress,
        }))
    }
}

fn track_url(url: &str) -> Result<reqwest::Url, String> {
    let parsed =
        reqwest::Url::parse(url.trim()).map_err(|_| "Use a valid HTTP or HTTPS track link")?;
    if matches!(parsed.scheme(), "http" | "https") && parsed.has_host() {
        Ok(parsed)
    } else {
        Err("Use a valid HTTP or HTTPS track link".into())
    }
}

fn library_error(error: sqlx::Error) -> String {
    if matches!(error, sqlx::Error::RowNotFound) {
        return "Track not found in Cue".into();
    }
    eprintln!("Cue MCP library error: {error}");
    "Could not access the Cue library".into()
}

#[tool_handler]
impl ServerHandler for CueMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("Cue", self.app.package_info().version.to_string()))
            .with_instructions("Manage the open Cue collection and download queue. Use find_tracks to resolve exact track IDs before editing or deleting.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Clone)]
    struct Probe;

    impl ServerHandler for Probe {}

    #[tokio::test]
    async fn local_http_accepts_mcp_and_rejects_browser_origins_and_foreign_hosts() {
        let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .unwrap();
        let endpoint = format!("http://{}/mcp", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            axum::serve(listener, router(|| Ok(Probe))).await.unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let initialize = || {
            client
                .post(&endpoint)
                .header("Accept", "application/json, text/event-stream")
                .json(&json!({
                    "jsonrpc": "2.0", "id": 1, "method": "initialize",
                    "params": {
                        "protocolVersion": "2025-11-25",
                        "capabilities": {},
                        "clientInfo": {"name": "test", "version": "0"}
                    }
                }))
        };

        let response = initialize().send().await.unwrap();
        assert_eq!(response.status(), 200);
        assert!(response.json::<serde_json::Value>().await.unwrap()["result"].is_object());
        for (header, value) in [("Origin", "https://example.com"), ("Host", "example.com")] {
            assert!(initialize()
                .header(header, value)
                .send()
                .await
                .unwrap()
                .status()
                .is_client_error());
        }
        server.abort();
    }
}
