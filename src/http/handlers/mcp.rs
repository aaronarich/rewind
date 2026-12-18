use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::actions::library;
use crate::actions::mcp::{
    self, CreatePlaylistInput, McpActionError, PlaylistTrackInput, SearchListensFilter, StatsFilter,
};
use crate::config::services::Spotify;
use crate::models::User;

const DEFAULT_PROTOCOL_VERSION: &str = "2025-03-26";
const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

const SERVER_INSTRUCTIONS: &str = "Rewind is the user's personal music listening history and scrobbler. \
Use get_listening_overview first to see which years exist in their library and whether Spotify playlist permissions are connected. \
Use get_listening_stats (supporting range, year, month across all years, custom from/to dates, and group_by_year=true for cross-year seasonal queries like December each year) and search_listens to explore their listening history. \
Use create_spotify_playlist or add_tracks_to_spotify_playlist to build Spotify playlists directly in their account—tracks with Spotify IDs in Rewind history resolve immediately without extra searches.";

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    jsonrpc: String,
    #[serde(default)]
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Deserialize)]
struct ToolCallParams {
    name: String,
    #[serde(default)]
    arguments: Value,
}

#[derive(Debug, Deserialize)]
struct PromptGetParams {
    name: String,
    #[serde(default)]
    arguments: Value,
}

#[derive(Debug, Deserialize)]
struct ArtistArgs {
    artist: String,
}

#[derive(Debug, Deserialize)]
struct AlbumArgs {
    artist: String,
    album: String,
}

#[derive(Debug, Deserialize)]
struct TrackArgs {
    artist: String,
    track: String,
}

#[derive(Debug, Deserialize)]
struct NowPlayingArgs {
    #[serde(default)]
    recent_limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct SpotifySearchArgs {
    query: String,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct ListPlaylistsArgs {
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct AddTracksArgs {
    playlist_id: String,
    #[serde(default)]
    tracks: Vec<PlaylistTrackInput>,
}

/// Stateless Streamable HTTP MCP endpoint (`POST /mcp`).
pub async fn handle(
    Authenticated(user): Authenticated<User>,
    spotify_config: Section<Spotify>,
    request: Request,
) -> laravel::Result<Response> {
    let raw = request.content().or_abort(400)?;
    let parsed: Value = match serde_json::from_slice(raw.as_ref()) {
        Ok(value) => value,
        Err(error) => {
            return Ok(Json(json_rpc_error(Value::Null, -32700, format!("Parse error: {error}"))).into_response());
        }
    };

    if let Value::Array(items) = parsed {
        if items.is_empty() {
            return Ok(Json(json_rpc_error(
                Value::Null,
                -32600,
                "Invalid Request: empty batch".to_owned(),
            ))
            .into_response());
        }

        let mut responses = Vec::new();
        for item in items {
            if let Some(reply) = dispatch_value(&user, &spotify_config, item).await? {
                responses.push(reply);
            }
        }

        if responses.is_empty() {
            return Ok("".with_status(202));
        }

        return Ok(Json(Value::Array(responses)).into_response());
    }

    match dispatch_value(&user, &spotify_config, parsed).await? {
        Some(reply) => Ok(Json(reply).into_response()),
        None => Ok("".with_status(202)),
    }
}

/// Stateless Streamable HTTP servers do not maintain unsolicited SSE streams (`GET`/`DELETE /mcp`).
pub async fn method_not_allowed() -> Response {
    Json(json!({
        "error": "Method not allowed. Send MCP JSON-RPC requests via POST /mcp."
    }))
    .with_status(405)
    .with_header("Allow", "POST")
}

async fn dispatch_value(user: &User, spotify_config: &Spotify, raw: Value) -> laravel::Result<Option<Value>> {
    let rpc: JsonRpcRequest = match serde_json::from_value(raw) {
        Ok(req) => req,
        Err(error) => {
            return Ok(Some(json_rpc_error(
                Value::Null,
                -32600,
                format!("Invalid Request: {error}"),
            )));
        }
    };

    if rpc.jsonrpc != "2.0" {
        return Ok(Some(json_rpc_error(
            rpc.id.unwrap_or(Value::Null),
            -32600,
            "Invalid Request: jsonrpc must be \"2.0\"".to_owned(),
        )));
    }

    // JSON-RPC notifications omit `id` and expect no JSON-RPC response payload.
    let Some(id) = rpc.id else {
        return Ok(None);
    };

    let response = match rpc.method.as_str() {
        "initialize" => json_rpc_result(id, handle_initialize(&rpc.params)),
        "ping" => json_rpc_result(id, json!({})),
        "tools/list" => json_rpc_result(id, json!({ "tools": tool_definitions() })),
        "tools/call" => handle_tool_call(id, user, spotify_config, rpc.params).await?,
        "prompts/list" => json_rpc_result(id, json!({ "prompts": prompt_definitions() })),
        "prompts/get" => handle_prompt_get(id, rpc.params),
        "resources/list" => json_rpc_result(id, json!({ "resources": [] })),
        other => json_rpc_error(id, -32601, format!("Method not found: {other}")),
    };

    Ok(Some(response))
}

fn handle_initialize(params: &Value) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    let negotiated = requested
        .filter(|version| SUPPORTED_PROTOCOL_VERSIONS.contains(version))
        .unwrap_or(DEFAULT_PROTOCOL_VERSION);

    json!({
        "protocolVersion": negotiated,
        "capabilities": {
            "tools": { "listChanged": false },
            "prompts": { "listChanged": false }
        },
        "serverInfo": {
            "name": env!("CARGO_PKG_NAME"),
            "version": env!("CARGO_PKG_VERSION")
        },
        "instructions": SERVER_INSTRUCTIONS
    })
}

async fn handle_tool_call(id: Value, user: &User, spotify_config: &Spotify, params: Value) -> laravel::Result<Value> {
    let call: ToolCallParams = match serde_json::from_value(params) {
        Ok(call) => call,
        Err(error) => {
            return Ok(json_rpc_error(
                id,
                -32602,
                format!("Invalid tools/call params: {error}"),
            ));
        }
    };

    let args = if call.arguments.is_null() {
        json!({})
    } else {
        call.arguments
    };

    let outcome: Result<Value, McpActionError> = match call.name.as_str() {
        "get_listening_overview" => mcp::listening_overview(user, spotify_config)
            .await
            .map(|res| serde_json::to_value(res).unwrap_or(Value::Null))
            .map_err(McpActionError::Internal),

        "get_listening_stats" => match serde_json::from_value::<StatsFilter>(args) {
            Ok(filters) => mcp::listening_stats(user.id, filters)
                .await
                .map(|res| serde_json::to_value(res).unwrap_or(Value::Null)),
            Err(error) => Err(McpActionError::User(format!("Invalid arguments: {error}"))),
        },

        "search_listens" => match serde_json::from_value::<SearchListensFilter>(args) {
            Ok(filters) => mcp::search_listens(user.id, filters)
                .await
                .map(|res| serde_json::to_value(res).unwrap_or(Value::Null)),
            Err(error) => Err(McpActionError::User(format!("Invalid arguments: {error}"))),
        },

        "get_artist_report" => match serde_json::from_value::<ArtistArgs>(args) {
            Ok(parsed) => match library::artist_report(user.id, parsed.artist.trim(), None).await? {
                Some(report) => Ok(json!({
                    "artist_name": report.artist_name,
                    "summary": report.summary,
                    "tracks": report.tracks,
                    "albums": report.albums,
                    "years": report.years,
                    "recent": report.recent,
                })),
                None => Err(McpActionError::User(format!(
                    "No listens found for artist '{}'.",
                    parsed.artist
                ))),
            },
            Err(error) => Err(McpActionError::User(format!("Invalid arguments: {error}"))),
        },

        "get_album_report" => match serde_json::from_value::<AlbumArgs>(args) {
            Ok(parsed) => match library::album_report(user.id, parsed.artist.trim(), parsed.album.trim()).await? {
                Some(report) => Ok(json!({
                    "artist_name": report.artist_name,
                    "release_name": report.release_name,
                    "summary": report.summary,
                    "tracks": report.tracks,
                    "years": report.years,
                    "recent": report.recent,
                })),
                None => Err(McpActionError::User(format!(
                    "No listens found for album '{}' by '{}'.",
                    parsed.album, parsed.artist
                ))),
            },
            Err(error) => Err(McpActionError::User(format!("Invalid arguments: {error}"))),
        },

        "get_track_report" => match serde_json::from_value::<TrackArgs>(args) {
            Ok(parsed) => match library::track_report(user.id, parsed.artist.trim(), parsed.track.trim()).await? {
                Some(report) => Ok(json!({
                    "artist_name": report.artist_name,
                    "track_name": report.track_name,
                    "summary": report.summary,
                    "albums": report.albums,
                    "years": report.years,
                    "recent": report.recent,
                })),
                None => Err(McpActionError::User(format!(
                    "No listens found for track '{}' by '{}'.",
                    parsed.track, parsed.artist
                ))),
            },
            Err(error) => Err(McpActionError::User(format!("Invalid arguments: {error}"))),
        },

        "get_now_playing" => match serde_json::from_value::<NowPlayingArgs>(args) {
            Ok(parsed) => mcp::now_playing_and_recent(user.id, parsed.recent_limit.unwrap_or(5))
                .await
                .map(|res| serde_json::to_value(res).unwrap_or(Value::Null))
                .map_err(McpActionError::Internal),
            Err(error) => Err(McpActionError::User(format!("Invalid arguments: {error}"))),
        },

        "search_spotify_tracks" => match serde_json::from_value::<SpotifySearchArgs>(args) {
            Ok(parsed) => {
                mcp::search_spotify_tracks(user.id, spotify_config, &parsed.query, parsed.limit.unwrap_or(10))
                    .await
                    .map(|tracks| json!({ "tracks": tracks }))
            }
            Err(error) => Err(McpActionError::User(format!("Invalid arguments: {error}"))),
        },

        "list_spotify_playlists" => match serde_json::from_value::<ListPlaylistsArgs>(args) {
            Ok(parsed) => mcp::list_spotify_playlists(user.id, spotify_config, parsed.limit.unwrap_or(20))
                .await
                .map(|playlists| json!({ "playlists": playlists })),
            Err(error) => Err(McpActionError::User(format!("Invalid arguments: {error}"))),
        },

        "create_spotify_playlist" => match serde_json::from_value::<CreatePlaylistInput>(args) {
            Ok(input) => mcp::create_spotify_playlist(user.id, spotify_config, input)
                .await
                .map(|res| serde_json::to_value(res).unwrap_or(Value::Null)),
            Err(error) => Err(McpActionError::User(format!("Invalid arguments: {error}"))),
        },

        "add_tracks_to_spotify_playlist" => match serde_json::from_value::<AddTracksArgs>(args) {
            Ok(parsed) => {
                mcp::add_tracks_to_spotify_playlist(user.id, spotify_config, &parsed.playlist_id, parsed.tracks)
                    .await
                    .map(|res| serde_json::to_value(res).unwrap_or(Value::Null))
            }
            Err(error) => Err(McpActionError::User(format!("Invalid arguments: {error}"))),
        },

        unknown => {
            return Ok(json_rpc_error(id, -32602, format!("Unknown tool: {unknown}")));
        }
    };

    match outcome {
        Ok(payload) => {
            let text = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
            Ok(json_rpc_result(
                id,
                json!({
                    "content": [{ "type": "text", "text": text }],
                    "isError": false
                }),
            ))
        }
        Err(McpActionError::User(message)) => Ok(json_rpc_result(
            id,
            json!({
                "content": [{ "type": "text", "text": message }],
                "isError": true
            }),
        )),
        Err(McpActionError::Internal(error)) => {
            tracing::error!(user_id = user.id, tool = %call.name, error = %error, "MCP tool failed");
            Ok(json_rpc_error(
                id,
                -32603,
                "Internal error while executing tool.".to_owned(),
            ))
        }
    }
}

fn handle_prompt_get(id: Value, params: Value) -> Value {
    let parsed: PromptGetParams = match serde_json::from_value(params) {
        Ok(p) => p,
        Err(error) => return json_rpc_error(id, -32602, format!("Invalid prompts/get params: {error}")),
    };

    match parsed.name.as_str() {
        "seasonal_playlist" => {
            let month = parsed
                .arguments
                .get("month")
                .and_then(Value::as_str)
                .unwrap_or("December");
            let playlist_name = parsed
                .arguments
                .get("playlist_name")
                .and_then(Value::as_str)
                .map(|n| format!(" Name the playlist \"{n}\"."))
                .unwrap_or_default();

            json_rpc_result(
                id,
                json!({
                    "description": format!("Create a diverse Spotify playlist from music listened to in {month} across every year."),
                    "messages": [{
                        "role": "user",
                        "content": {
                            "type": "text",
                            "text": format!(
                                "Look at all the music I listened to in {month} across every year in my Rewind history \
                                 (use get_listening_stats with month and group_by_year=true). Identify the different styles, \
                                 moods, artists, and eras from each year, then create a well-curated Spotify playlist that \
                                 captures that variety.{playlist_name} Share the playlist link and a brief year-by-year breakdown."
                            )
                        }
                    }]
                }),
            )
        }
        "listening_recap" => {
            let period = parsed
                .arguments
                .get("period")
                .and_then(Value::as_str)
                .unwrap_or("this past year");

            json_rpc_result(
                id,
                json!({
                    "description": "Summarize listening habits, top artists, albums, and tracks for a period.",
                    "messages": [{
                        "role": "user",
                        "content": {
                            "type": "text",
                            "text": format!(
                                "Give me a listening recap for {period} using my Rewind history. Highlight my top artists, \
                                 albums, and tracks, plus any interesting patterns or shifts."
                            )
                        }
                    }]
                }),
            )
        }
        unknown => json_rpc_error(id, -32602, format!("Unknown prompt: {unknown}")),
    }
}

fn json_rpc_result(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn json_rpc_error(id: Value, code: i64, message: String) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message
        }
    })
}

fn prompt_definitions() -> Value {
    json!([
        {
            "name": "seasonal_playlist",
            "description": "Create a Spotify playlist representing the different types of music listened to in a given month across every year.",
            "arguments": [
                {
                    "name": "month",
                    "description": "Month name or number (e.g. December or 12).",
                    "required": true
                },
                {
                    "name": "playlist_name",
                    "description": "Optional custom name for the Spotify playlist.",
                    "required": false
                }
            ]
        },
        {
            "name": "listening_recap",
            "description": "Generate a personalized recap of top artists, albums, and tracks for a chosen time period.",
            "arguments": [
                {
                    "name": "period",
                    "description": "Time period to recap (e.g. 2024, last 30 days, December 2023).",
                    "required": false
                }
            ]
        }
    ])
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "get_listening_overview",
            "description": "Get an overview of the user's Rewind listening library: total plays, unique artists/tracks, listening hours, plays broken down by year, currently playing track, and Spotify connection / playlist permission status.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true,
                "openWorldHint": false
            }
        },
        {
            "name": "get_listening_stats",
            "description": "Get top artists, top tracks (including Spotify track IDs when known), and top albums for any time window. Supports preset ranges (7d, 30d, 90d, 365d, all), custom from/to dates, a specific year, or a calendar month (1-12) across ALL years. Set group_by_year=true with month=12 to see a year-by-year breakdown of every December.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "range": {
                        "type": "string",
                        "enum": ["7d", "30d", "90d", "365d", "all"],
                        "description": "Preset rolling window (ignored if year, month, from, or to is provided)."
                    },
                    "from": {
                        "type": "string",
                        "description": "Start date (YYYY-MM-DD or RFC3339 timestamp, UTC)."
                    },
                    "to": {
                        "type": "string",
                        "description": "End date (YYYY-MM-DD inclusive or RFC3339 timestamp, UTC)."
                    },
                    "year": {
                        "type": "integer",
                        "description": "Filter to a specific 4-digit year (e.g. 2024)."
                    },
                    "month": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 12,
                        "description": "Filter to a calendar month (1=January .. 12=December). Works with year (one month) or without year (that month across every year)."
                    },
                    "group_by_year": {
                        "type": "boolean",
                        "description": "When true, also returns a per-year breakdown (each year's listen count, top artists, top tracks, and top albums)."
                    },
                    "limit": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 50,
                        "description": "Max items per chart (default 15, max 50)."
                    }
                },
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true,
                "openWorldHint": false
            }
        },
        {
            "name": "search_listens",
            "description": "Search and paginate individual listening events in the user's history by text query, artist, album, source, date range, year, or calendar month (works across all years when year is omitted).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Substring search across artist, track, and album names." },
                    "artist": { "type": "string", "description": "Filter by artist name (substring match)." },
                    "album": { "type": "string", "description": "Filter by album/release name (substring match)." },
                    "source": { "type": "string", "description": "Filter by scrobble source (e.g. spotify, listenbrainz, lastfm)." },
                    "from": { "type": "string", "description": "Start date (YYYY-MM-DD or RFC3339)." },
                    "to": { "type": "string", "description": "End date (YYYY-MM-DD inclusive or RFC3339)." },
                    "year": { "type": "integer", "description": "Filter to a specific 4-digit year." },
                    "month": { "type": "integer", "minimum": 1, "maximum": 12, "description": "Filter to a calendar month (1-12), with or without year." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Results per page (default 25, max 100)." },
                    "offset": { "type": "integer", "minimum": 0, "description": "Pagination offset (default 0)." }
                },
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true,
                "openWorldHint": false
            }
        },
        {
            "name": "get_artist_report",
            "description": "Get a detailed listening report for one artist: total plays, listening time, plays by year, top tracks, top albums, and recent plays.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "artist": { "type": "string", "description": "Artist name (case-insensitive)." }
                },
                "required": ["artist"],
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true,
                "openWorldHint": false
            }
        },
        {
            "name": "get_album_report",
            "description": "Get a detailed listening report for one album: total plays, plays by year, per-track play counts, and recent plays.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "artist": { "type": "string", "description": "Artist name (case-insensitive)." },
                    "album": { "type": "string", "description": "Album/release name (case-insensitive)." }
                },
                "required": ["artist", "album"],
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true,
                "openWorldHint": false
            }
        },
        {
            "name": "get_track_report",
            "description": "Get a detailed listening report for one track: total plays, plays by year, albums it appeared on, and recent plays.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "artist": { "type": "string", "description": "Artist name (case-insensitive)." },
                    "track": { "type": "string", "description": "Track name (case-insensitive)." }
                },
                "required": ["artist", "track"],
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true,
                "openWorldHint": false
            }
        },
        {
            "name": "get_now_playing",
            "description": "Get what the user is currently playing (if anything) along with their most recent listens.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "recent_limit": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 50,
                        "description": "Number of recent listens to include (default 5)."
                    }
                },
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true,
                "openWorldHint": false
            }
        },
        {
            "name": "search_spotify_tracks",
            "description": "Search Spotify's catalog for tracks and return their Spotify track IDs and URIs.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Spotify search query (e.g. 'artist:\"Radiohead\" track:\"Reckoner\"' or free text)." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 20, "description": "Maximum tracks to return (default 10)." }
                },
                "required": ["query"],
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true,
                "openWorldHint": true
            }
        },
        {
            "name": "list_spotify_playlists",
            "description": "List the user's Spotify playlists (requires a connected Spotify account).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50, "description": "Maximum playlists to return (default 20)." }
                },
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true,
                "openWorldHint": true
            }
        },
        {
            "name": "create_spotify_playlist",
            "description": "Create a new Spotify playlist in the user's connected Spotify account and populate it with tracks. Each track can specify spotify_id/spotify_uri directly, or artist + track (which Rewind automatically resolves via stored Spotify IDs in listening history first, then Spotify catalog search). Duplicate tracks are removed automatically.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Playlist title (1-100 characters)." },
                    "description": { "type": "string", "description": "Optional playlist description (up to 300 characters)." },
                    "public": { "type": "boolean", "description": "Whether the playlist is public (default false / private)." },
                    "tracks": {
                        "type": "array",
                        "description": "Tracks to add to the playlist.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "spotify_uri": { "type": "string", "description": "Optional Spotify URI (spotify:track:...)." },
                                "spotify_id": { "type": "string", "description": "Optional 22-character Spotify track ID." },
                                "artist": { "type": "string", "description": "Artist name (used if spotify_uri/spotify_id is not provided)." },
                                "track": { "type": "string", "description": "Track title (used if spotify_uri/spotify_id is not provided)." },
                                "album": { "type": "string", "description": "Optional album name to help disambiguate search matches." }
                            },
                            "additionalProperties": false
                        }
                    }
                },
                "required": ["name"],
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": false,
                "destructiveHint": false,
                "openWorldHint": true
            }
        },
        {
            "name": "add_tracks_to_spotify_playlist",
            "description": "Add tracks to an existing Spotify playlist by playlist_id, resolving artist + track names via Rewind history and Spotify search when Spotify IDs are not provided.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "playlist_id": { "type": "string", "description": "Target Spotify playlist ID." },
                    "tracks": {
                        "type": "array",
                        "description": "Tracks to append to the playlist.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "spotify_uri": { "type": "string" },
                                "spotify_id": { "type": "string" },
                                "artist": { "type": "string" },
                                "track": { "type": "string" },
                                "album": { "type": "string" }
                            },
                            "additionalProperties": false
                        }
                    }
                },
                "required": ["playlist_id", "tracks"],
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": false,
                "destructiveHint": false,
                "openWorldHint": true
            }
        }
    ])
}
