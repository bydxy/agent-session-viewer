use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

use agent_core::discovery::{
    discover_sources, resolve_codex_home, CodexHomeOrigin, DiscoveryEnv, SourceArtifactKind,
};
use agent_core::error::CoreError;
use tempfile::TempDir;

fn make_env(
    explicit_root: Option<&Path>,
    codex_home_env: Option<&Path>,
    home_dir: Option<&Path>,
    userprofile_dir: Option<&Path>,
) -> DiscoveryEnv {
    DiscoveryEnv {
        explicit_root: explicit_root.map(Path::to_path_buf),
        codex_home_env: codex_home_env.map(Path::to_path_buf),
        home_dir: home_dir.map(Path::to_path_buf),
        userprofile_dir: userprofile_dir.map(Path::to_path_buf),
    }
}

#[test]
fn resolves_codex_home_in_documented_precedence_order() {
    let temp = TempDir::new().expect("temp directory should be created");
    let explicit = temp.path().join("explicit");
    let env_root = temp.path().join("env-root");
    let home = temp.path().join("home");
    let userprofile = temp.path().join("profile");

    for path in [
        explicit.clone(),
        env_root.clone(),
        home.join(".codex"),
        userprofile.join(".codex"),
    ] {
        fs::create_dir_all(path).expect("candidate codex directory should be created");
    }

    let resolved = resolve_codex_home(&make_env(
        Some(&explicit),
        Some(&env_root),
        Some(&home),
        Some(&userprofile),
    ))
    .expect("explicit root should win");
    assert_eq!(resolved.root, explicit);
    assert_eq!(resolved.source, CodexHomeOrigin::Explicit);
    assert!(!resolved
        .display_path
        .contains(explicit.to_string_lossy().as_ref()));

    let resolved = resolve_codex_home(&make_env(
        None,
        Some(&env_root),
        Some(&home),
        Some(&userprofile),
    ))
    .expect("environment root should win");
    assert_eq!(resolved.root, env_root);
    assert_eq!(resolved.source, CodexHomeOrigin::EnvVar);

    let resolved = resolve_codex_home(&make_env(None, None, Some(&home), Some(&userprofile)))
        .expect("home root should be used as fallback");
    assert_eq!(resolved.root, home.join(".codex"));
    assert_eq!(resolved.source, CodexHomeOrigin::HomeFallback);

    let resolved = resolve_codex_home(&make_env(None, None, None, Some(&userprofile)))
        .expect("user profile should be used as final fallback");
    assert_eq!(resolved.root, userprofile.join(".codex"));
    assert_eq!(resolved.source, CodexHomeOrigin::HomeFallback);
}

#[test]
fn resolution_without_any_candidate_is_an_error() {
    let error = resolve_codex_home(&make_env(None, None, None, None))
        .expect_err("at least one source directory is required");
    assert!(matches!(error, CoreError::NotFound { .. }));
}

#[test]
fn discovers_rollouts_metadata_and_preserves_source_files() {
    let temp = TempDir::new().expect("temp directory should be created");
    let root = temp.path().join("codex-home");
    let sessions = root.join("sessions").join("nested");
    fs::create_dir_all(&sessions).expect("sessions directory should be created");
    fs::write(sessions.join("z-last.jsonl"), b"last\n").expect("rollout should be written");
    fs::write(sessions.join("a-first.jsonl.zst"), b"compressed-fixture")
        .expect("compressed fixture should be written");
    fs::write(sessions.join("ignored.txt"), b"ignore").expect("ignored fixture should be written");
    fs::write(root.join("session_index.jsonl"), b"index\n").expect("index should be written");
    fs::write(root.join("state_5.sqlite"), b"state").expect("state hint should be written");
    fs::write(root.join("thread_history-main"), b"history")
        .expect("history hint should be written");

    let before = snapshot_files(
        &root,
        &[
            "sessions/nested/z-last.jsonl",
            "sessions/nested/a-first.jsonl.zst",
            "session_index.jsonl",
            "state_5.sqlite",
            "thread_history-main",
        ],
    );
    let report = discover_sources(&root).expect("source discovery should succeed");
    let after = snapshot_files(
        &root,
        &[
            "sessions/nested/z-last.jsonl",
            "sessions/nested/a-first.jsonl.zst",
            "session_index.jsonl",
            "state_5.sqlite",
            "thread_history-main",
        ],
    );

    assert_eq!(before, after, "discovery must not mutate source files");
    assert_eq!(report.rollouts.len(), 2);
    let relative_paths: Vec<_> = report
        .rollouts
        .iter()
        .map(|artifact| artifact.relative_path.as_str())
        .collect();
    assert_eq!(
        relative_paths,
        vec![
            "sessions/nested/a-first.jsonl.zst",
            "sessions/nested/z-last.jsonl"
        ]
    );
    assert_eq!(report.rollouts[0].kind, SourceArtifactKind::RolloutZstd);
    assert_eq!(
        report.rollouts[0].size_bytes,
        b"compressed-fixture".len() as u64
    );
    assert_eq!(report.rollouts[1].kind, SourceArtifactKind::RolloutJsonl);
    assert_eq!(report.rollouts[1].size_bytes, b"last\n".len() as u64);
    assert!(report
        .rollouts
        .iter()
        .all(|artifact| !artifact.file_key.is_empty()));
    let second_report = discover_sources(&root).expect("repeated discovery should succeed");
    let first_keys: Vec<_> = report
        .rollouts
        .iter()
        .map(|artifact| artifact.file_key.as_str())
        .collect();
    let second_keys: Vec<_> = second_report
        .rollouts
        .iter()
        .map(|artifact| artifact.file_key.as_str())
        .collect();
    assert_eq!(first_keys, second_keys, "file identity keys must be stable");
    assert_eq!(
        report.session_index.as_ref().map(|artifact| artifact.kind),
        Some(SourceArtifactKind::SessionIndex)
    );
    let hint_paths: Vec<_> = report
        .metadata_hints
        .iter()
        .map(|artifact| artifact.relative_path.as_str())
        .collect();
    assert_eq!(hint_paths, vec!["state_5.sqlite", "thread_history-main"]);
    assert!(report.warnings.is_empty());
    assert!(!report
        .codex_home_display
        .contains(root.to_string_lossy().as_ref()));
}

#[test]
fn discovers_rollouts_from_archived_sessions() {
    let temp = TempDir::new().expect("temp directory should be created");
    let root = temp.path().join("codex-home");
    fs::create_dir_all(root.join("sessions")).expect("sessions directory should be created");
    let archived = root.join("archived_sessions").join("2026").join("12");
    fs::create_dir_all(&archived).expect("archived directory should be created");
    fs::write(archived.join("archived.jsonl"), b"{}\n")
        .expect("archived rollout should be written");

    let report = discover_sources(&root).expect("archived source discovery should succeed");

    assert_eq!(report.rollouts.len(), 1);
    assert_eq!(
        report.rollouts[0].relative_path,
        "archived_sessions/2026/12/archived.jsonl"
    );
}

#[cfg(unix)]
#[test]
fn skips_bad_symlink_and_continues_scanning_other_rollouts() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new().expect("temp directory should be created");
    let root = temp.path().join("codex-home");
    let sessions = root.join("sessions");
    fs::create_dir_all(&sessions).expect("sessions directory should be created");
    fs::write(sessions.join("valid.jsonl"), b"{}\n").expect("valid rollout should be written");
    symlink(
        temp.path().join("outside.jsonl"),
        sessions.join("bad-link.jsonl"),
    )
    .expect("bad symlink should be created");

    let report = discover_sources(&root).expect("bad links must not abort discovery");

    assert_eq!(report.rollouts.len(), 1);
    assert!(report
        .warnings
        .iter()
        .any(|warning| warning.contains("symlink")));
}

#[test]
fn missing_sessions_directory_is_reported_as_a_warning() {
    let temp = TempDir::new().expect("temp directory should be created");
    let root = temp.path().join("empty-home");
    fs::create_dir_all(&root).expect("root should be created");

    let report = discover_sources(&root).expect("an empty root is still readable");
    assert!(report.rollouts.is_empty());
    assert!(report.session_index.is_none());
    assert!(report
        .warnings
        .iter()
        .any(|warning| warning.contains("sessions")));
}

#[test]
fn missing_root_returns_not_found() {
    let temp = TempDir::new().expect("temp directory should be created");
    let missing = temp.path().join("does-not-exist");
    let error = discover_sources(&missing).expect_err("missing root must fail");
    assert!(matches!(error, CoreError::NotFound { .. }));
}

#[test]
fn file_root_returns_an_error() {
    let temp = TempDir::new().expect("temp directory should be created");
    let file_root = temp.path().join("root-file");
    fs::write(&file_root, b"not a directory").expect("fixture should be written");

    let error = discover_sources(&file_root).expect_err("a file cannot be a discovery root");
    assert!(matches!(error, CoreError::InvalidArgument { .. }));
}

#[test]
fn skips_missing_home_codex_directory_and_uses_existing_userprofile_codex() {
    let temp = TempDir::new().expect("temp directory should be created");
    let home = temp.path().join("home");
    let userprofile = temp.path().join("profile");
    fs::create_dir_all(userprofile.join(".codex")).expect("profile codex directory should exist");

    let resolved = resolve_codex_home(&make_env(None, None, Some(&home), Some(&userprofile)))
        .expect("existing USERPROFILE codex directory should be selected");

    assert_eq!(resolved.root, userprofile.join(".codex"));
}

#[cfg(unix)]
#[test]
fn unreadable_sessions_directory_returns_permission_denied() {
    use std::os::unix::fs::PermissionsExt;

    let temp = TempDir::new().expect("temp directory should be created");
    let root = temp.path().join("permission-home");
    let sessions = root.join("sessions");
    fs::create_dir_all(&sessions).expect("sessions directory should be created");
    let original = fs::metadata(&sessions)
        .expect("sessions metadata should be readable")
        .permissions();
    let mut restricted = original.clone();
    restricted.set_mode(0o000);
    fs::set_permissions(&sessions, restricted).expect("permissions should be changed");

    let result = discover_sources(&root);

    fs::set_permissions(&sessions, original).expect("permissions should be restored");
    assert!(matches!(result, Err(CoreError::PermissionDenied { .. })));
}

fn snapshot_files(root: &Path, relative_paths: &[&str]) -> Vec<(u64, u128, u64)> {
    relative_paths
        .iter()
        .map(|relative| {
            let path = root.join(relative);
            let bytes = fs::read(&path).expect("fixture should be readable");
            let metadata = fs::metadata(&path).expect("fixture metadata should be readable");
            let mtime_ns = metadata
                .modified()
                .expect("fixture mtime should be readable")
                .duration_since(UNIX_EPOCH)
                .expect("fixture mtime should be after epoch")
                .as_nanos();
            (fnv1a(&bytes), mtime_ns, metadata.len())
        })
        .collect()
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    })
}
