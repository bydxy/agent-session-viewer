use std::collections::HashMap;
use std::env;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use agent_core::discovery::{discover_sources, resolve_codex_home, DiscoveryEnv};
use agent_core::error::{safe_path_display, CoreError};
use agent_core::export::{preview_export, write_export_file};
use agent_core::index::IndexStore;
use agent_core::model::{ArchiveUpdateBatch, ExportFormat, SessionStatus};
use agent_core::parser::CODEX_PARSER_VERSION;
use agent_core::redact::Redactor;
use agent_core::stats::compute_stats_overview;
use agent_core::watcher::{sync_codex_home_once, ArchiveWatcher, WatcherConfig};
use clap::{Args, Parser, Subcommand, ValueEnum};
use serde::Serialize;
use serde_json::{json, Value};
use tokio::sync::{broadcast, RwLock};

const DEFAULT_PORT: u16 = 4180;
const DEFAULT_INDEX_DIR: &str = "agent-session-viewer";

#[derive(Debug, Parser)]
#[command(name = "agent", version, about = "Agent Session Viewer CLI")]
pub struct Cli {
    #[arg(long, global = true)]
    pub codex_home: Option<PathBuf>,
    #[arg(long, global = true)]
    pub index: Option<PathBuf>,
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Scan,
    Search(SearchArgs),
    Stats,
    Export(ExportArgs),
    RebuildIndex,
    Doctor,
    Serve(ServeArgs),
}

#[derive(Debug, Args)]
pub struct SearchArgs {
    pub query: String,
    #[arg(long)]
    pub session: Option<String>,
    #[arg(long, default_value_t = 50)]
    pub limit: u32,
}

#[derive(Debug, Args)]
pub struct ExportArgs {
    pub session_id: String,
    #[arg(long, value_enum)]
    pub format: CliExportFormat,
    #[arg(long)]
    pub out: PathBuf,
    #[arg(long)]
    pub yes: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliExportFormat {
    Json,
    Markdown,
}

#[derive(Debug, Args)]
pub struct ServeArgs {
    #[arg(long, default_value_t = DEFAULT_PORT)]
    pub port: u16,
    #[arg(long)]
    pub web_dist: Option<PathBuf>,
}

#[derive(Debug, Clone)]
struct AppConfig {
    codex_home: PathBuf,
    codex_home_display: String,
    index: PathBuf,
}

impl AppConfig {
    fn from_cli(cli: &Cli) -> Result<Self, CoreError> {
        let resolution = resolve_codex_home(&DiscoveryEnv {
            explicit_root: cli.codex_home.clone(),
            codex_home_env: env::var_os("CODEX_HOME").map(PathBuf::from),
            home_dir: env::var_os("HOME").map(PathBuf::from),
            userprofile_dir: env::var_os("USERPROFILE").map(PathBuf::from),
        })?;
        let index = match &cli.index {
            Some(path) => path.clone(),
            None => env::temp_dir().join(DEFAULT_INDEX_DIR).join("index.sqlite"),
        };
        if index.starts_with(&resolution.root) {
            return Err(CoreError::invalid_argument(
                "index path must be outside codex_home",
            ));
        }
        Ok(Self {
            codex_home: resolution.root,
            codex_home_display: resolution.display_path,
            index,
        })
    }

    fn open_store(&self) -> Result<IndexStore, CoreError> {
        if let Some(parent) = self.index.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| CoreError::io("create index directory", parent, error))?;
        }
        IndexStore::open(&self.index, CODEX_PARSER_VERSION)
    }

    fn sync(&self) -> Result<ArchiveUpdateBatch, CoreError> {
        let mut store = self.open_store()?;
        sync_codex_home_once(&self.codex_home, &mut store)
    }

    fn resolved_codex_home_display(&self) -> Option<String> {
        self.codex_home
            .is_dir()
            .then(|| self.codex_home_display.clone())
    }
}

pub async fn run(cli: Cli) -> Result<(), String> {
    let config = AppConfig::from_cli(&cli).map_err(|error| error.to_string())?;
    match cli.command {
        Command::Scan => command_scan(&config, cli.json).map_err(|error| error.to_string()),
        Command::Search(args) => {
            command_search(&config, args, cli.json).map_err(|error| error.to_string())
        }
        Command::Stats => command_stats(&config, cli.json).map_err(|error| error.to_string()),
        Command::Export(args) => {
            command_export(&config, args, cli.json).map_err(|error| error.to_string())
        }
        Command::RebuildIndex => {
            command_rebuild(&config, cli.json).map_err(|error| error.to_string())
        }
        Command::Doctor => command_doctor(&config, cli.json).map_err(|error| error.to_string()),
        Command::Serve(args) => serve(config, args).await.map_err(|error| error.to_string()),
    }
}

fn print_json_or<T: Serialize>(value: &T, json_output: bool, text: impl FnOnce() -> String) {
    if json_output {
        match serde_json::to_string_pretty(value) {
            Ok(value) => println!("{value}"),
            Err(error) => eprintln!("failed to serialize output: {error}"),
        }
    } else {
        println!("{}", text());
    }
}

fn command_scan(config: &AppConfig, json_output: bool) -> Result<(), CoreError> {
    let batch = config.sync()?;
    let store = config.open_store()?;
    let sessions = store.all_session_summaries()?;
    let result = json!({
        "sessions": sessions.len(),
        "new_events": batch.new_events,
        "parse_errors": batch.parse_errors,
        "codex_home_display": config.codex_home_display,
    });
    print_json_or(&result, json_output, || {
        format!(
            "sessions={} new_events={} parse_errors={} codex_home={}",
            sessions.len(),
            batch.new_events,
            batch.parse_errors,
            config.codex_home_display
        )
    });
    Ok(())
}

fn command_search(
    config: &AppConfig,
    args: SearchArgs,
    json_output: bool,
) -> Result<(), CoreError> {
    config.sync()?;
    let store = config.open_store()?;
    let redactor = Redactor::new()?;
    let mut hits = store.search_events(
        &args.query,
        args.session.as_deref(),
        Some(&config.codex_home),
        args.limit,
    )?;
    for hit in &mut hits {
        hit.snippet = redactor.redact_str(&hit.snippet).0;
        hit.source.file = redactor.redact_path_display(&hit.source.file).0;
    }
    print_json_or(&hits, json_output, || {
        hits.iter()
            .map(|hit| format!("{} {} {}", hit.session_id, hit.kind, hit.snippet))
            .collect::<Vec<_>>()
            .join("\n")
    });
    Ok(())
}

fn load_stats(config: &AppConfig) -> Result<agent_core::model::StatsOverview, CoreError> {
    config.sync()?;
    let store = config.open_store()?;
    let sessions = store.all_session_summaries()?;
    let mut events = Vec::new();
    for session in &sessions {
        if let Some(page) = store.get_session_detail(&session.id, 0, session.event_count)? {
            events.extend(page.events);
        }
    }
    Ok(compute_stats_overview(&sessions, &events))
}

fn command_stats(config: &AppConfig, json_output: bool) -> Result<(), CoreError> {
    let stats = load_stats(config)?;
    print_json_or(&stats, json_output, || {
        format!(
            "sessions={} events={} errors={} tokens={:?}",
            stats.total_sessions, stats.total_events, stats.total_errors, stats.token_total
        )
    });
    Ok(())
}

fn command_rebuild(config: &AppConfig, json_output: bool) -> Result<(), CoreError> {
    let mut store = config.open_store()?;
    store.rebuild_reset()?;
    let batch = sync_codex_home_once(&config.codex_home, &mut store)?;
    print_json_or(&batch, json_output, || {
        format!(
            "rebuild complete: sessions_added={} new_events={} parse_errors={}",
            batch.added_sessions, batch.new_events, batch.parse_errors
        )
    });
    Ok(())
}

fn command_doctor(config: &AppConfig, json_output: bool) -> Result<(), CoreError> {
    let discovery = discover_sources(&config.codex_home)?;
    let sync_error = config.sync().err().map(|error| error.to_string());
    let store = config.open_store()?;
    let diagnostics =
        store.diagnostics(Some(config.codex_home_display.clone()), sync_error.clone())?;
    let result = json!({"diagnostics": diagnostics, "codex_home_display": config.codex_home_display, "discovery": {"warnings": discovery.warnings}, "error": sync_error});
    print_json_or(&result, json_output, || {
        format!(
            "codex_home={} sessions={} events={} parse_errors={} warnings={}",
            config.codex_home_display,
            diagnostics.indexed_sessions,
            diagnostics.indexed_events,
            diagnostics.parse_errors,
            discovery.warnings.join("; ")
        )
    });
    Ok(())
}

fn command_export(
    config: &AppConfig,
    args: ExportArgs,
    json_output: bool,
) -> Result<(), CoreError> {
    config.sync()?;
    let store = config.open_store()?;
    let summary = store
        .all_session_summaries()?
        .into_iter()
        .find(|item| item.id == args.session_id)
        .ok_or_else(|| CoreError::not_found("session"))?;
    let page = store
        .get_session_detail(&args.session_id, 0, summary.event_count)?
        .ok_or_else(|| CoreError::not_found("session"))?;
    let format = match args.format {
        CliExportFormat::Json => ExportFormat::Json,
        CliExportFormat::Markdown => ExportFormat::Markdown,
    };
    let preview = preview_export(&page, format, &Redactor::new()?)?;
    if !args.yes {
        print_json_or(&preview, json_output, || {
            format!("{}\n{}", preview.warnings.join("\n"), preview.content)
        });
        return Err(CoreError::invalid_argument(
            "export requires --yes after reviewing the preview",
        ));
    }
    write_export_file(&args.out, &preview, Some(&config.codex_home))?;
    let result = json!({"written": safe_path_display(&args.out), "redacted_count": preview.redacted_count, "warnings": preview.warnings});
    print_json_or(&result, json_output, || {
        format!("export written to {}", safe_path_display(&args.out))
    });
    Ok(())
}

#[derive(Clone)]
struct ServerState {
    config: AppConfig,
    updates: broadcast::Sender<ArchiveUpdateBatch>,
    last_update: Arc<RwLock<ArchiveUpdateBatch>>,
    web_dist: Option<PathBuf>,
    port: u16,
}

async fn serve(config: AppConfig, args: ServeArgs) -> Result<(), CoreError> {
    let _ = config.open_store()?;
    let listener = TcpListener::bind(("127.0.0.1", args.port))
        .map_err(|error| CoreError::io("bind local server", "127.0.0.1", error))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| CoreError::io("configure local server", "127.0.0.1", error))?;
    let port = listener
        .local_addr()
        .map_err(|error| CoreError::io("read local server address", "127.0.0.1", error))?
        .port();
    let (tx, _) = broadcast::channel(64);
    let initial = ArchiveUpdateBatch {
        added_sessions: 0,
        updated_session_ids: Vec::new(),
        new_events: 0,
        parse_errors: 0,
        indexing_in_progress: false,
    };
    let last_update = Arc::new(RwLock::new(initial));
    let mut watcher_handle = None;
    if config.codex_home.is_dir() {
        let (watcher, mut receiver) = ArchiveWatcher::start(
            config.codex_home.clone(),
            config.index.clone(),
            WatcherConfig::default(),
        )
        .await?;
        watcher_handle = Some(watcher);
        let updates_tx = tx.clone();
        let last = last_update.clone();
        tokio::spawn(async move {
            while let Some(update) = receiver.recv().await {
                *last.write().await = update.clone();
                let _ = updates_tx.send(update);
            }
        });
    }
    let state = Arc::new(ServerState {
        config,
        updates: tx,
        last_update,
        web_dist: args.web_dist.or_else(|| {
            let path = PathBuf::from("apps/web/dist");
            path.is_dir().then_some(path)
        }),
        port,
    });
    println!("http://127.0.0.1:{port}");
    std::io::stdout()
        .flush()
        .map_err(|error| CoreError::io("flush local server address", "127.0.0.1", error))?;
    let accept_result = loop {
        match listener.accept() {
            Ok((stream, _)) => {
                let state = state.clone();
                tokio::spawn(async move {
                    if let Err(error) = handle_connection(stream, state).await {
                        tracing::debug!("request failed: {error}");
                    }
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            Err(error) => break Err(CoreError::io("accept local request", "127.0.0.1", error)),
        }
    };
    if let Some(watcher) = watcher_handle {
        let _ = watcher.shutdown().await;
    }
    accept_result
}

struct Request {
    method: String,
    target: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

async fn handle_connection(stream: TcpStream, state: Arc<ServerState>) -> Result<(), CoreError> {
    let port = state.port;
    let parsed = tokio::task::spawn_blocking(move || -> Result<(TcpStream, Request), CoreError> {
        let mut stream = stream;
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(10)));
        let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(10)));
        let request = read_request(&mut stream)?;
        Ok((stream, request))
    })
    .await
    .map_err(|error| CoreError::database(format!("read HTTP request failed: {error}")))?;
    let (stream, request) = parsed?;
    if !valid_origin_and_host(&request, port) {
        tokio::task::spawn_blocking(move || {
            let mut stream = stream;
            write_response(&mut stream, 403, "text/plain; charset=utf-8", b"Forbidden")
        })
        .await
        .map_err(|error| CoreError::database(format!("write HTTP response failed: {error}")))??;
        return Ok(());
    }
    let (path, query) = split_target(&request.target);
    if path == "/api/events" && request.method == "GET" {
        return handle_sse(stream, state).await;
    }
    let path = path.to_owned();
    let query = query.to_owned();
    tokio::task::spawn_blocking(move || {
        let mut stream = stream;
        let response = route_request(&request, &path, &query, &state);
        match response {
            Ok((status, content_type, body)) => {
                write_response(&mut stream, status, content_type, &body)
            }
            Err(error) => {
                let status = match &error {
                    CoreError::InvalidArgument { .. } => 400,
                    CoreError::NotFound { .. } => 404,
                    _ => 500,
                };
                let body = serde_json::to_vec(&json!({"message": error.to_string()}))
                    .map_err(CoreError::json)?;
                write_response(&mut stream, status, "application/json", &body)
            }
        }
    })
    .await
    .map_err(|error| CoreError::database(format!("request handler failed: {error}")))?
}

fn route_request(
    request: &Request,
    path: &str,
    query: &str,
    state: &ServerState,
) -> Result<(u16, &'static str, Vec<u8>), CoreError> {
    if request.method == "GET" && path == "/api/state" {
        return json_response(app_state(state)?);
    }
    if request.method == "GET" && path == "/api/sessions" {
        return json_response(list_sessions(state, query)?);
    }
    if request.method == "GET" && path == "/api/search" {
        return json_response(search_sessions(state, query)?);
    }
    if request.method == "GET" && path == "/api/stats" {
        return json_response(load_stats(&state.config)?);
    }
    if request.method == "GET" && path.starts_with("/api/sessions/") {
        let parts = path
            .trim_start_matches("/api/sessions/")
            .split('/')
            .map(percent_decode)
            .collect::<Result<Vec<_>, _>>()?;
        if parts.len() == 1 {
            let params = parse_query(query);
            let offset = parse_u64(params.get("offset"), 0);
            let limit = parse_u64(params.get("limit"), 100).min(500);
            let store = state.config.open_store()?;
            return match store.get_session_detail(&parts[0], offset, limit)? {
                Some(page) => json_response(page),
                None => Ok((
                    404,
                    "application/json",
                    serde_json::to_vec(&json!({"message":"session not found"}))
                        .map_err(CoreError::json)?,
                )),
            };
        }
        if parts.len() == 4 && parts[1] == "events" && parts[3] == "raw" {
            let store = state.config.open_store()?;
            let raw = store
                .get_event_raw(&parts[2])?
                .ok_or_else(|| CoreError::not_found("event"))?;
            let redacted = Redactor::new()?.redact_json(&raw, &["raw"]).0;
            return json_response(redacted);
        }
    }
    if request.method == "POST" && path == "/api/index/rebuild" {
        let mut store = state.config.open_store()?;
        store.rebuild_reset()?;
        let update = if state.config.codex_home.is_dir() {
            sync_codex_home_once(&state.config.codex_home, &mut store)?
        } else {
            ArchiveUpdateBatch {
                added_sessions: 0,
                updated_session_ids: Vec::new(),
                new_events: 0,
                parse_errors: 0,
                indexing_in_progress: false,
            }
        };
        let _ = state.updates.send(update);
        return json_response(json!({"ok":true}));
    }
    if request.method == "POST" && (path == "/api/export/preview" || path == "/api/export") {
        return handle_export(request, state, path == "/api/export");
    }
    if request.method == "POST" && path == "/api/open-url" {
        let body = parse_json_body(request)?;
        let url = body
            .get("url")
            .and_then(Value::as_str)
            .ok_or_else(|| CoreError::invalid_argument("url is required"))?;
        if !valid_http_url(url) {
            return Ok((
                400,
                "application/json",
                serde_json::to_vec(&json!({"message":"Only valid HTTP(S) URLs can be opened."}))
                    .map_err(CoreError::json)?,
            ));
        }
        return json_response(json!({"ok":true}));
    }
    if request.method == "POST"
        && (path == "/api/codex-home/select" || path == "/api/codex-home/open")
    {
        return Ok((
            501,
            "application/json",
            serde_json::to_vec(
                &json!({"message":"Codex home selection is unavailable in headless mode."}),
            )
            .map_err(CoreError::json)?,
        ));
    }
    serve_static(request, path, state)
}

fn app_state(state: &ServerState) -> Result<Value, CoreError> {
    let store = state.config.open_store()?;
    let display = state.config.resolved_codex_home_display();
    let diagnostics = store.diagnostics(display.clone(), None)?;
    Ok(
        json!({"version":env!("CARGO_PKG_VERSION"),"platform":env::consts::OS,"codex_home_display":display,"diagnostics":diagnostics,"indexing_in_progress":false}),
    )
}

fn list_sessions(state: &ServerState, query: &str) -> Result<Value, CoreError> {
    let params = parse_query(query);
    let limit = parse_u64(params.get("limit"), 50).min(200) as u32;
    let offset = parse_u64(params.get("cursor"), 0);
    let filter = params.get("filter").and_then(|value| parse_status(value));
    let store = state.config.open_store()?;
    let sessions = store.list_sessions(
        params.get("query").map(String::as_str),
        filter,
        limit,
        offset,
    )?;
    let total = store.all_session_summaries()?.len();
    Ok(
        json!({"sessions":sessions,"total":total,"next_cursor": if sessions.len() as u64 + offset < total as u64 {Some((offset + sessions.len() as u64).to_string())} else {None::<String>}}),
    )
}

fn search_sessions(state: &ServerState, query: &str) -> Result<Value, CoreError> {
    let params = parse_query(query);
    let text = params.get("query").cloned().unwrap_or_default();
    let limit = parse_u64(params.get("limit"), 50).min(200) as u32;
    let store = state.config.open_store()?;
    let mut hits = store.search_events(&text, None, Some(&state.config.codex_home), limit)?;
    let redactor = Redactor::new()?;
    for hit in &mut hits {
        hit.snippet = redactor.redact_str(&hit.snippet).0;
        hit.source.file = redactor.redact_path_display(&hit.source.file).0;
    }
    Ok(json!({"hits":hits,"total":hits.len(),"next_cursor":Value::Null}))
}

fn handle_export(
    request: &Request,
    state: &ServerState,
    write: bool,
) -> Result<(u16, &'static str, Vec<u8>), CoreError> {
    let body = parse_json_body(request)?;
    let session_id = body
        .get("session_id")
        .and_then(Value::as_str)
        .ok_or_else(|| CoreError::invalid_argument("session_id is required"))?;
    let format = match body.get("format").and_then(Value::as_str) {
        Some("markdown") => ExportFormat::Markdown,
        Some("json") => ExportFormat::Json,
        _ => {
            return Ok((
                400,
                "application/json",
                serde_json::to_vec(&json!({"message":"format must be json or markdown"}))
                    .map_err(CoreError::json)?,
            ))
        }
    };
    let store = state.config.open_store()?;
    let summary = store
        .all_session_summaries()?
        .into_iter()
        .find(|item| item.id == session_id)
        .ok_or_else(|| CoreError::not_found("session"))?;
    let page = store
        .get_session_detail(session_id, 0, summary.event_count)?
        .ok_or_else(|| CoreError::not_found("session"))?;
    let preview = preview_export(&page, format, &Redactor::new()?)?;
    if !write {
        return json_response(preview);
    }
    if body.get("confirmed").and_then(Value::as_bool) != Some(true) {
        return Ok((
            400,
            "application/json",
            serde_json::to_vec(&json!({"message":"confirmed must be true"}))
                .map_err(CoreError::json)?,
        ));
    }
    let destination = body
        .get("destination")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| CoreError::invalid_argument("destination is required"))?;
    write_export_file(
        Path::new(destination),
        &preview,
        Some(&state.config.codex_home),
    )?;
    json_response(json!({"ok":true}))
}

fn static_content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json" | "map") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn serve_static(
    request: &Request,
    path: &str,
    state: &ServerState,
) -> Result<(u16, &'static str, Vec<u8>), CoreError> {
    if request.method != "GET" {
        return Ok((404, "text/plain; charset=utf-8", b"Not Found".to_vec()));
    }
    let Some(root) = &state.web_dist else {
        return Ok((404, "text/plain; charset=utf-8", b"Not Found".to_vec()));
    };
    let decoded = percent_decode(path)?;
    let relative = if decoded == "/" {
        "index.html"
    } else {
        decoded.trim_start_matches('/')
    };
    let relative_path = Path::new(relative);
    if relative.contains('\\')
        || relative_path.components().next().is_none()
        || !relative_path
            .components()
            .all(|component| matches!(component, std::path::Component::Normal(_)))
    {
        return Ok((403, "text/plain; charset=utf-8", b"Forbidden".to_vec()));
    }
    let Ok(canonical_root) = root.canonicalize() else {
        return Ok((404, "text/plain; charset=utf-8", b"Not Found".to_vec()));
    };
    let target = canonical_root.join(relative_path);
    let Ok(canonical_target) = target.canonicalize() else {
        return Ok((404, "text/plain; charset=utf-8", b"Not Found".to_vec()));
    };
    if !canonical_target.starts_with(&canonical_root) {
        return Ok((403, "text/plain; charset=utf-8", b"Forbidden".to_vec()));
    }
    if !canonical_target.is_file() {
        return Ok((404, "text/plain; charset=utf-8", b"Not Found".to_vec()));
    }
    let mut body = std::fs::read(&canonical_target)
        .map_err(|error| CoreError::io("read web asset", &canonical_target, error))?;
    let content_type = static_content_type(&canonical_target);
    if content_type.starts_with("text/html") {
        let text = String::from_utf8(body)
            .map_err(|_| CoreError::invalid_argument("web asset is not UTF-8"))?;
        body = text
            .replace(
                "</head>",
                "<script>window.__ASV_LOCAL_WEB__=true;</script></head>",
            )
            .into_bytes();
    }
    Ok((200, content_type, body))
}

async fn handle_sse(mut stream: TcpStream, state: Arc<ServerState>) -> Result<(), CoreError> {
    let initial = state.last_update.read().await.clone();
    let payload = serde_json::to_string(&initial).map_err(CoreError::json)?;
    stream = tokio::task::spawn_blocking(move || -> Result<TcpStream, CoreError> {
        let headers = b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n\r\n";
        stream
            .write_all(headers)
            .map_err(|error| CoreError::io("write SSE headers", "127.0.0.1", error))?;
        let first = format!("event: archive://updated\ndata: {payload}\n\n");
        stream
            .write_all(first.as_bytes())
            .map_err(|error| CoreError::io("write SSE event", "127.0.0.1", error))?;
        Ok(stream)
    })
    .await
    .map_err(|error| CoreError::database(format!("SSE handshake failed: {error}")))??;
    let mut receiver = state.updates.subscribe();
    let mut current_stream = stream;
    loop {
        tokio::select! {
            received = receiver.recv() => {
                match received {
                    Ok(update) => {
                        let payload = serde_json::to_string(&update).map_err(CoreError::json)?;
                        let event = format!("event: archive://updated\ndata: {payload}\n\n");
                        let (next_stream, write_ok) = tokio::task::spawn_blocking(move || {
                            let ok = current_stream.write_all(event.as_bytes()).is_ok();
                            (current_stream, ok)
                        })
                        .await
                        .map_err(|error| CoreError::database(format!("SSE write failed: {error}")))?;
                        if !write_ok {
                            return Ok(());
                        }
                        current_stream = next_stream;
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => return Ok(()),
                }
            }
            _ = tokio::time::sleep(std::time::Duration::from_secs(25)) => {
                let (next_stream, write_ok) = tokio::task::spawn_blocking(move || {
                    let ok = current_stream.write_all(b": keepalive\n\n").is_ok();
                    (current_stream, ok)
                })
                .await
                .map_err(|error| CoreError::database(format!("SSE heartbeat failed: {error}")))?;
                if !write_ok {
                    return Ok(());
                }
                current_stream = next_stream;
            }
        }
    }
}

fn read_request(stream: &mut TcpStream) -> Result<Request, CoreError> {
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 4096];
    let header_end;
    loop {
        let count = stream
            .read(&mut chunk)
            .map_err(|error| CoreError::io("read HTTP request", "127.0.0.1", error))?;
        if count == 0 {
            return Err(CoreError::invalid_argument("empty HTTP request"));
        }
        buffer.extend_from_slice(&chunk[..count]);
        if let Some(index) = buffer.windows(4).position(|value| value == b"\r\n\r\n") {
            header_end = index + 4;
            break;
        }
        if buffer.len() > 1_048_576 {
            return Err(CoreError::invalid_argument(
                "HTTP request headers are too large",
            ));
        }
    }
    let header = String::from_utf8(buffer[..header_end].to_vec())
        .map_err(|_| CoreError::invalid_argument("HTTP headers are not UTF-8"))?;
    let mut lines = header.split("\r\n");
    let request_line = lines
        .next()
        .ok_or_else(|| CoreError::invalid_argument("missing request line"))?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default().to_owned();
    let mut headers = HashMap::new();
    for line in lines {
        if let Some((key, value)) = line.split_once(':') {
            headers.insert(key.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    let length = headers
        .get("content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    if length > 1_048_576 {
        return Err(CoreError::invalid_argument(
            "HTTP request body is too large",
        ));
    }
    let mut body = buffer[header_end..].to_vec();
    while body.len() < length {
        let count = stream
            .read(&mut chunk)
            .map_err(|error| CoreError::io("read HTTP body", "127.0.0.1", error))?;
        if count == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..count]);
    }
    body.truncate(length);
    Ok(Request {
        method,
        target,
        headers,
        body,
    })
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> Result<(), CoreError> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        _ => "Error",
    };
    let header = format!("HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    stream
        .write_all(header.as_bytes())
        .map_err(|error| CoreError::io("write HTTP response", "127.0.0.1", error))?;
    stream
        .write_all(body)
        .map_err(|error| CoreError::io("write HTTP response body", "127.0.0.1", error))
}

fn json_response<T: Serialize>(value: T) -> Result<(u16, &'static str, Vec<u8>), CoreError> {
    Ok((
        200,
        "application/json",
        serde_json::to_vec(&value).map_err(CoreError::json)?,
    ))
}
fn split_target(target: &str) -> (&str, &str) {
    target
        .split_once('?')
        .map_or((target, ""), |(path, query)| (path, query))
}
fn parse_query(value: &str) -> HashMap<String, String> {
    value
        .split('&')
        .filter(|item| !item.is_empty())
        .filter_map(|item| item.split_once('='))
        .filter_map(|(key, val)| Some((percent_decode(key).ok()?, percent_decode(val).ok()?)))
        .collect()
}
fn parse_u64(value: Option<&String>, default: u64) -> u64 {
    value.and_then(|item| item.parse().ok()).unwrap_or(default)
}
fn parse_status(value: &str) -> Option<SessionStatus> {
    match value {
        "active" => Some(SessionStatus::Active),
        "completed" => Some(SessionStatus::Completed),
        "error" => Some(SessionStatus::Error),
        "unknown" => Some(SessionStatus::Unknown),
        _ => None,
    }
}
fn parse_json_body(request: &Request) -> Result<Value, CoreError> {
    serde_json::from_slice(&request.body).map_err(CoreError::json)
}
fn percent_decode(value: &str) -> Result<String, CoreError> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return Err(CoreError::invalid_argument("invalid URL encoding"));
            }
            let high = hex_digit(bytes[index + 1])
                .ok_or_else(|| CoreError::invalid_argument("invalid URL encoding"))?;
            let low = hex_digit(bytes[index + 2])
                .ok_or_else(|| CoreError::invalid_argument("invalid URL encoding"))?;
            out.push(high * 16 + low);
            index += 3;
        } else if bytes[index] == b'+' {
            out.push(b' ');
            index += 1;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).map_err(|_| CoreError::invalid_argument("URL is not UTF-8"))
}
fn hex_digit(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}
fn valid_origin_and_host(request: &Request, port: u16) -> bool {
    let Some(host) = request.headers.get("host") else {
        return false;
    };
    let expected_a = format!("127.0.0.1:{port}");
    let expected_b = format!("localhost:{port}");
    if host != &expected_a && host != &expected_b {
        return false;
    }
    if let Some(origin) = request.headers.get("origin") {
        let lower = origin.to_ascii_lowercase();
        let prefix = if lower.starts_with("http://") {
            7
        } else if lower.starts_with("https://") {
            8
        } else {
            return false;
        };
        let authority = &lower[prefix..]
            .split('/')
            .next()
            .unwrap_or_default()
            .split('?')
            .next()
            .unwrap_or_default()
            .split('#')
            .next()
            .unwrap_or_default();
        *authority == expected_a || *authority == expected_b
    } else {
        true
    }
}
fn valid_http_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://"))
        && !url.chars().any(char::is_whitespace)
        && url
            .split_once("://")
            .is_some_and(|(_, rest)| !rest.is_empty() && !rest.starts_with('/'))
}
