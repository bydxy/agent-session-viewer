use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use agent_core::watcher::{ArchiveWatcher, WatcherConfig};
use agent_desktop::backend::DesktopBackend;
use serde_json::json;

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let codex_home = PathBuf::from(
        args.next()
            .ok_or("usage: bench_desktop_191gb <codex_home> <db_path> [--abort-after-ms N]")?,
    );
    let db_path = PathBuf::from(
        args.next()
            .ok_or("usage: bench_desktop_191gb <codex_home> <db_path> [--abort-after-ms N]")?,
    );
    let mut abort_after_ms: Option<u64> = None;
    if let Some(flag) = args.next() {
        if flag == "--abort-after-ms" {
            let val = args.next().ok_or("missing value for --abort-after-ms")?;
            abort_after_ms = Some(val.parse::<u64>()?);
        }
    }

    let start_new = Instant::now();
    let backend = DesktopBackend::new(Some(codex_home.clone()), db_path.clone())?;
    let backend_new_ms = start_new.elapsed().as_secs_f64() * 1000.0;

    let start_initial_read = Instant::now();
    let initial_page = backend.list_sessions(None, None, Some(50), None)?;
    let initial_list_ms = start_initial_read.elapsed().as_secs_f64() * 1000.0;

    let start_watcher = Instant::now();
    let (watcher, mut updates) = ArchiveWatcher::start_with_writer(
        codex_home,
        db_path.clone(),
        WatcherConfig::default(),
        Some(Arc::clone(&backend.writer)),
    )
    .await?;
    let watcher_start_ms = start_watcher.elapsed().as_secs_f64() * 1000.0;

    let stream_start = Instant::now();
    let mut first_batch_ms: Option<f64> = None;
    let mut first_batch_sessions = 0_u64;
    let mut batches = 0_u64;
    let mut max_ui_list_ms = 0.0_f64;
    let mut max_ui_detail_ms = 0.0_f64;
    let mut max_ui_stats_ms = 0.0_f64;
    let mut probe_count = 0_u64;
    let mut completed = false;

    loop {
        if let Some(limit_ms) = abort_after_ms {
            if stream_start.elapsed() >= Duration::from_millis(limit_ms) {
                break;
            }
        }
        let next = tokio::time::timeout(Duration::from_millis(400), updates.recv()).await;
        match next {
            Ok(Some(batch)) => {
                batches += 1;
                if first_batch_ms.is_none() && (batch.added_sessions > 0 || batch.new_events > 0) {
                    first_batch_ms = Some(stream_start.elapsed().as_secs_f64() * 1000.0);
                    first_batch_sessions = batch.added_sessions;
                }
                let t_list = Instant::now();
                let page = backend.list_sessions(None, None, Some(50), None)?;
                max_ui_list_ms = max_ui_list_ms.max(t_list.elapsed().as_secs_f64() * 1000.0);
                if let Some(first) = page.sessions.first() {
                    let t_detail = Instant::now();
                    let _ = backend.session_detail(&first.id, Some(0), Some(120))?;
                    max_ui_detail_ms =
                        max_ui_detail_ms.max(t_detail.elapsed().as_secs_f64() * 1000.0);
                }
                if probe_count % 5 == 0 {
                    let t_stats = Instant::now();
                    let _ = backend.stats_overview()?;
                    max_ui_stats_ms = max_ui_stats_ms.max(t_stats.elapsed().as_secs_f64() * 1000.0);
                }
                probe_count += 1;
                if !batch.indexing_in_progress {
                    completed = true;
                    break;
                }
            }
            Ok(None) => break,
            Err(_) => {
                let t_list = Instant::now();
                let _ = backend.list_sessions(None, None, Some(50), None)?;
                max_ui_list_ms = max_ui_list_ms.max(t_list.elapsed().as_secs_f64() * 1000.0);
                probe_count += 1;
            }
        }
    }

    let total_elapsed_ms = stream_start.elapsed().as_secs_f64() * 1000.0;
    let final_page = backend.list_sessions(None, None, Some(50), None)?;
    let final_stats = backend.stats_overview()?;

    let shutdown_start = Instant::now();
    watcher.shutdown().await?;
    let shutdown_ms = shutdown_start.elapsed().as_secs_f64() * 1000.0;

    let db_bytes = fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0);
    let report = json!({
        "backend_new_ms": (backend_new_ms * 100.0).round() / 100.0,
        "initial_list_ms": (initial_list_ms * 100.0).round() / 100.0,
        "initial_sessions": initial_page.total,
        "watcher_start_ms": (watcher_start_ms * 100.0).round() / 100.0,
        "first_batch_ms": first_batch_ms.map(|v| (v * 100.0).round() / 100.0),
        "first_batch_sessions": first_batch_sessions,
        "batches_emitted": batches,
        "completed": completed,
        "total_elapsed_ms": (total_elapsed_ms * 100.0).round() / 100.0,
        "shutdown_ms": (shutdown_ms * 100.0).round() / 100.0,
        "max_ui_list_ms": (max_ui_list_ms * 100.0).round() / 100.0,
        "max_ui_detail_ms": (max_ui_detail_ms * 100.0).round() / 100.0,
        "max_ui_stats_ms": (max_ui_stats_ms * 100.0).round() / 100.0,
        "ui_probes": probe_count,
        "indexed_sessions": final_page.total,
        "indexed_events": final_stats.total_events,
        "db_size_mb": ((db_bytes as f64 / (1024.0 * 1024.0)) * 100.0).round() / 100.0,
    });
    println!("{report}");
    Ok(())
}
