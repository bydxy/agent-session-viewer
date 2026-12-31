use std::collections::HashMap;
use std::env;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use agent_core::discovery::{
    discover_sources, ensure_outside_codex_home, resolve_codex_home, CodexHomeOrigin, DiscoveryEnv,
    SourceArtifactKind,
};
use agent_core::error::{safe_path_display, CoreError};
use agent_core::export::{preview_export, write_export_file};
use agent_core::index::IndexStore;
use agent_core::model::{
    AppDiagnostics, ArchiveUpdateBatch, ExportFormat, SessionStatus, SourceDiagnostics,
};
use agent_core::parser::CODEX_PARSER_VERSION;
use agent_core::redact::{sha256_hex, Redactor};
use agent_core::watcher::{sync_codex_home_once, ArchiveWatcher, DbWriteActor, WatcherConfig};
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
    codex_home_origin: String,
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
        ensure_outside_codex_home(&index, &resolution.root)?;
        Ok(Self {
            codex_home: resolution.root,
            codex_home_display: resolution.display_path,
            codex_home_origin: match resolution.source {
                CodexHomeOrigin::Explicit => "explicit",
                CodexHomeOrigin::EnvVar => "env_var",
                CodexHomeOrigin::HomeFallback => "home_fallback",
            }
            .to_owned(),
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

    fn open_read_store(&self) -> Result<IndexStore, CoreError> {
        IndexStore::open_read_only(&self.index, CODEX_PARSER_VERSION)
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
    store.compute_stats_overview()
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
    let mut diagnostics =
        store.diagnostics(Some(config.codex_home_display.clone()), sync_error.clone())?;
    diagnostics.source = source_diagnostics(&config.codex_home, &config.codex_home_origin);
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
    let mut store = config.open_store()?;
    let page = store
        .get_session_detail_for_export(&args.session_id)?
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

struct ActiveCliWatcher {
    watcher: ArchiveWatcher,
    relay: tokio::task::JoinHandle<()>,
}

#[derive(Clone)]
struct ServerState {
    config: AppConfig,
    writer: Arc<DbWriteActor>,
    lifecycle_lock: Arc<tokio::sync::Mutex<()>>,
    watcher: Arc<Mutex<Option<ActiveCliWatcher>>>,
    watcher_generation: Arc<AtomicU64>,
    shutting_down: Arc<AtomicBool>,
    updates: broadcast::Sender<ArchiveUpdateBatch>,
    last_update: Arc<RwLock<ArchiveUpdateBatch>>,
    previewed_exports: Arc<Mutex<HashMap<(String, &'static str), String>>>,
    web_dist: Option<PathBuf>,
    port: u16,
}

fn cli_idle_batch() -> ArchiveUpdateBatch {
    ArchiveUpdateBatch {
        added_sessions: 0,
        updated_session_ids: Vec::new(),
        new_events: 0,
        parse_errors: 0,
        indexing_in_progress: false,
    }
}

async fn start_cli_watcher_locked(state: &Arc<ServerState>) -> Result<(), CoreError> {
    if state.shutting_down.load(Ordering::Acquire) {
        return Ok(());
    }
    state.watcher_generation.fetch_add(1, Ordering::AcqRel);
    let previous = state
        .watcher
        .lock()
        .map_err(|_| CoreError::database("cli watcher lock poisoned"))?
        .take();
    if let Some(previous) = previous {
        let shutdown_res = previous.watcher.shutdown().await;
        previous.relay.abort();
        let _ = previous.relay.await;
        if let Err(error) = shutdown_res {
            let idle = cli_idle_batch();
            *state.last_update.write().await = idle.clone();
            let _ = state.updates.send(idle);
            return Err(error);
        }
    }
    if !state.config.codex_home.is_dir() {
        let idle = cli_idle_batch();
        *state.last_update.write().await = idle.clone();
        let _ = state.updates.send(idle);
        return Ok(());
    }
    let starting = ArchiveUpdateBatch {
        indexing_in_progress: true,
        ..cli_idle_batch()
    };
    *state.last_update.write().await = starting.clone();
    let _ = state.updates.send(starting);

    let my_gen = state.watcher_generation.fetch_add(1, Ordering::AcqRel) + 1;
    let (watcher, mut receiver) = match ArchiveWatcher::start_with_writer(
        state.config.codex_home.clone(),
        state.config.index.clone(),
        WatcherConfig::default(),
        Some(Arc::clone(&state.writer)),
    )
    .await
    {
        Ok(pair) => pair,
        Err(error) => {
            let idle = cli_idle_batch();
            *state.last_update.write().await = idle.clone();
            let _ = state.updates.send(idle);
            return Err(error);
        }
    };
    let relay_state = Arc::clone(state);
    let relay = tokio::spawn(async move {
        while let Some(update) = receiver.recv().await {
            if relay_state.shutting_down.load(Ordering::Acquire)
                || relay_state.watcher_generation.load(Ordering::Acquire) != my_gen
            {
                break;
            }
            *relay_state.last_update.write().await = update.clone();
            let _ = relay_state.updates.send(update);
        }
        if !relay_state.shutting_down.load(Ordering::Acquire)
            && relay_state.watcher_generation.load(Ordering::Acquire) == my_gen
        {
            let should_emit_idle = relay_state.last_update.read().await.indexing_in_progress;
            if should_emit_idle {
                let idle = cli_idle_batch();
                *relay_state.last_update.write().await = idle.clone();
                let _ = relay_state.updates.send(idle);
            }
        }
    });
    let mut slot = state
        .watcher
        .lock()
        .map_err(|_| CoreError::database("cli watcher lock poisoned"))?;
    if !state.shutting_down.load(Ordering::Acquire)
        && state.watcher_generation.load(Ordering::Acquire) == my_gen
    {
        *slot = Some(ActiveCliWatcher { watcher, relay });
        return Ok(());
    }
    drop(slot);
    let _ = watcher.shutdown().await;
    Ok(())
}

async fn serve(config: AppConfig, args: ServeArgs) -> Result<(), CoreError> {
    if let Some(parent) = config.index.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| CoreError::io("create index directory", parent, error))?;
    }
    let writer = Arc::new(DbWriteActor::open(
        config.index.clone(),
        CODEX_PARSER_VERSION.to_owned(),
    )?);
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
    let last_update = Arc::new(RwLock::new(cli_idle_batch()));
    let state = Arc::new(ServerState {
        config,
        writer,
        lifecycle_lock: Arc::new(tokio::sync::Mutex::new(())),
        watcher: Arc::new(Mutex::new(None)),
        watcher_generation: Arc::new(AtomicU64::new(0)),
        shutting_down: Arc::new(AtomicBool::new(false)),
        updates: tx,
        last_update,
        previewed_exports: Arc::new(Mutex::new(HashMap::new())),
        web_dist: args.web_dist.or_else(|| {
            let path = PathBuf::from("apps/web/dist");
            path.is_dir().then_some(path)
        }),
        port,
    });
    {
        let _lifecycle = state.lifecycle_lock.lock().await;
        start_cli_watcher_locked(&state).await?;
    }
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
    state.shutting_down.store(true, Ordering::SeqCst);
    state.watcher_generation.fetch_add(1, Ordering::SeqCst);
    let active = state.watcher.lock().ok().and_then(|mut guard| guard.take());
    if let Some(active) = active {
        let _ = active.watcher.shutdown().await;
        active.relay.abort();
        let _ = active.relay.await;
    }
    state.writer.shutdown();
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
    let response = if request.method == "GET" && path == "/api/state" {
        app_state_async(&state).await.and_then(json_response)
    } else if request.method == "POST" && path == "/api/index/rebuild" {
        rebuild_index_http(&state).await
    } else {
        let path = path.to_owned();
        let query = query.to_owned();
        let state_ref = Arc::clone(&state);
        tokio::task::spawn_blocking(move || route_request(&request, &path, &query, &state_ref))
            .await
            .map_err(|error| CoreError::database(format!("request handler failed: {error}")))?
    };
    tokio::task::spawn_blocking(move || {
        let mut stream = stream;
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
    .map_err(|error| CoreError::database(format!("write HTTP response failed: {error}")))?
}

fn route_request(
    request: &Request,
    path: &str,
    query: &str,
    state: &ServerState,
) -> Result<(u16, &'static str, Vec<u8>), CoreError> {
    if request.method == "GET" && path == "/api/diagnostics" {
        return json_response(diagnostics(state)?);
    }
    if request.method == "GET" && path == "/api/sessions" {
        return json_response(list_sessions(state, query)?);
    }
    if request.method == "GET" && path == "/api/search" {
        return json_response(search_sessions(state, query)?);
    }
    if request.method == "GET" && path == "/api/stats" {
        let stats = state.config.open_read_store()?.compute_stats_overview()?;
        return json_response(stats);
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
            let limit = parse_u64(params.get("limit"), 500).min(2_000);
            let store = state.config.open_read_store()?;
            return match store.get_session_detail(&parts[0], offset, limit)? {
                Some(page) => {
                    let redactor = Redactor::shared()?;
                    let (redacted, _) = redactor.redact_detail_page(page, Some(131_072));
                    json_response(redacted)
                }
                None => Ok((
                    404,
                    "application/json",
                    serde_json::to_vec(&json!({"message":"session not found"}))
                        .map_err(CoreError::json)?,
                )),
            };
        }
        if parts.len() == 4 && parts[1] == "events" && parts[3] == "raw" {
            let store = state.config.open_read_store()?;
            let raw = store
                .get_event_raw_for_session(&parts[0], &parts[2])?
                .ok_or_else(|| CoreError::not_found("event"))?;
            let redacted = Redactor::shared()?.redact_json(&raw, &["raw"]).0;
            return json_response(redacted);
        }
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

async fn rebuild_index_http(
    state: &Arc<ServerState>,
) -> Result<(u16, &'static str, Vec<u8>), CoreError> {
    let _lifecycle = state.lifecycle_lock.lock().await;
    if state.shutting_down.load(Ordering::Acquire) {
        return Err(CoreError::invalid_argument("server is shutting down"));
    }
    state.watcher_generation.fetch_add(1, Ordering::AcqRel);
    let previous = state
        .watcher
        .lock()
        .map_err(|_| CoreError::database("cli watcher lock poisoned"))?
        .take();
    if let Some(previous) = previous {
        let shutdown_res = previous.watcher.shutdown().await;
        previous.relay.abort();
        let _ = previous.relay.await;
        if let Err(error) = shutdown_res {
            let idle = cli_idle_batch();
            *state.last_update.write().await = idle.clone();
            let _ = state.updates.send(idle);
            return Err(error);
        }
    }
    if let Ok(mut tickets) = state.previewed_exports.lock() {
        tickets.clear();
    }
    let writer = Arc::clone(&state.writer);
    let reset_res = tokio::task::spawn_blocking(move || {
        writer.run(|writer_store| writer_store.rebuild_reset())
    })
    .await
    .map_err(|error| CoreError::database(format!("rebuild task failed: {error}")))?;
    if let Err(error) = reset_res {
        let idle = cli_idle_batch();
        *state.last_update.write().await = idle.clone();
        let _ = state.updates.send(idle);
        return Err(error);
    }
    let next = ArchiveUpdateBatch {
        indexing_in_progress: state.config.codex_home.is_dir(),
        ..cli_idle_batch()
    };
    *state.last_update.write().await = next.clone();
    let _ = state.updates.send(next);
    if state.config.codex_home.is_dir() {
        start_cli_watcher_locked(state).await?;
    }
    json_response(json!({"ok":true}))
}

async fn app_state_async(state: &Arc<ServerState>) -> Result<Value, CoreError> {
    let indexing = state.last_update.read().await.indexing_in_progress;
    let state_clone = Arc::clone(state);
    let (display, diagnostics) = tokio::task::spawn_blocking(
        move || -> Result<(Option<String>, AppDiagnostics), CoreError> {
            Ok((
                state_clone.config.resolved_codex_home_display(),
                diagnostics(&state_clone)?,
            ))
        },
    )
    .await
    .map_err(|error| CoreError::database(format!("app state task failed: {error}")))??;
    Ok(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "platform": env::consts::OS,
        "codex_home_display": display,
        "diagnostics": diagnostics,
        "indexing_in_progress": indexing,
    }))
}

fn diagnostics(state: &ServerState) -> Result<AppDiagnostics, CoreError> {
    let store = state.config.open_read_store()?;
    let display = state.config.resolved_codex_home_display();
    let mut diagnostics = store.diagnostics(display, None)?;
    diagnostics.source =
        source_diagnostics(&state.config.codex_home, &state.config.codex_home_origin);
    Ok(diagnostics)
}

fn source_diagnostics(home: &Path, origin: &str) -> SourceDiagnostics {
    let mut diagnostics = SourceDiagnostics {
        origin: Some(origin.to_owned()),
        root_found: false,
        ..SourceDiagnostics::default()
    };
    match discover_sources(home) {
        Ok(report) => {
            diagnostics.root_found = true;
            diagnostics.sessions_found = report
                .rollouts
                .iter()
                .any(|artifact| artifact.relative_path.starts_with("sessions/"));
            diagnostics.archived_sessions_found = report
                .rollouts
                .iter()
                .any(|artifact| artifact.relative_path.starts_with("archived_sessions/"));
            diagnostics.rollout_files = report
                .rollouts
                .iter()
                .filter(|artifact| artifact.relative_path.starts_with("sessions/"))
                .count() as u64;
            diagnostics.archived_rollout_files = report
                .rollouts
                .iter()
                .filter(|artifact| artifact.relative_path.starts_with("archived_sessions/"))
                .count() as u64;
            diagnostics.session_index_found = report.session_index.is_some();
            diagnostics.state_sqlite_found = report
                .metadata_hints
                .iter()
                .any(|artifact| artifact.kind == SourceArtifactKind::StateSqlite);
            diagnostics.warnings = report.warnings;
        }
        Err(error) => diagnostics
            .warnings
            .push(Redactor::redact_diagnostic_text(&error.to_string())),
    }
    diagnostics
}

fn list_sessions(state: &ServerState, query: &str) -> Result<Value, CoreError> {
    let params = parse_query(query);
    let limit = parse_u64(params.get("limit"), 50).min(200) as u32;
    let offset = parse_u64(params.get("cursor"), 0);
    let filter = params.get("filter").and_then(|value| parse_status(value));
    let query_text = params.get("query").map(String::as_str);
    let store = state.config.open_read_store()?;
    let redactor = Redactor::shared()?;
    let (raw_sessions, total) = store.list_sessions_paged(query_text, filter, limit, offset)?;
    let sessions = raw_sessions
        .into_iter()
        .map(|summary| redactor.redact_summary(&summary).0)
        .collect::<Vec<_>>();
    Ok(
        json!({"sessions":sessions,"total":total,"next_cursor": if sessions.len() as u64 + offset < total {Some((offset + sessions.len() as u64).to_string())} else {None::<String>}}),
    )
}

fn search_sessions(state: &ServerState, query: &str) -> Result<Value, CoreError> {
    let params = parse_query(query);
    let text = params.get("query").cloned().unwrap_or_default();
    let limit = parse_u64(params.get("limit"), 50).clamp(1, 200) as u32;
    let offset = parse_u64(params.get("cursor"), 0);
    let store = state.config.open_read_store()?;
    let (hits, total) =
        store.search_events_paged(&text, None, Some(&state.config.codex_home), limit, offset)?;
    let next_cursor = if offset.saturating_add(hits.len() as u64) < total {
        Some((offset + hits.len() as u64).to_string())
    } else {
        None::<String>
    };
    Ok(json!({"hits":hits,"total":total,"next_cursor":next_cursor}))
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
    let (format, format_key) = match body.get("format").and_then(Value::as_str) {
        Some("markdown") => (ExportFormat::Markdown, "markdown"),
        Some("json") => (ExportFormat::Json, "json"),
        _ => {
            return Ok((
                400,
                "application/json",
                serde_json::to_vec(&json!({"message":"format must be json or markdown"}))
                    .map_err(CoreError::json)?,
            ))
        }
    };
    let mut store = state.config.open_read_store()?;
    let page = store
        .get_session_detail_for_export(session_id)?
        .ok_or_else(|| CoreError::not_found("session"))?;
    drop(store);
    let redactor = Redactor::shared()?;
    let preview = preview_export(&page, format, redactor)?;
    let digest = format!(
        "{}:{}",
        preview.content.len(),
        sha256_hex(preview.content.as_bytes())
    );
    let ticket_key = (session_id.to_owned(), format_key);
    if !write {
        if let Ok(mut tickets) = state.previewed_exports.lock() {
            tickets.insert(ticket_key, digest);
        }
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
    let expected_digest = state
        .previewed_exports
        .lock()
        .map_err(|_| CoreError::database("preview ticket lock poisoned"))?
        .get(&ticket_key)
        .cloned()
        .ok_or_else(|| {
            CoreError::invalid_argument("export requires reviewing the redaction preview first")
        })?;
    if expected_digest != digest {
        return Err(CoreError::invalid_argument(
            "session content changed after preview; reopen preview before exporting",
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
    if let Ok(mut tickets) = state.previewed_exports.lock() {
        tickets.remove(&ticket_key);
    }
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
    let mut receiver = state.updates.subscribe();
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
