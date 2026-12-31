//! Read-only discovery of Codex source artifacts under `CODEX_HOME`.

use std::fs::{self, DirEntry, File, Metadata};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::error::{safe_path_display, CoreError};

/// The source that supplied a resolved Codex home directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodexHomeOrigin {
    /// A caller supplied an explicit directory.
    Explicit,
    /// The `CODEX_HOME` environment variable supplied the directory.
    EnvVar,
    /// The directory was derived from `HOME` or `USERPROFILE`.
    HomeFallback,
}

/// A resolved Codex home and the safe value used for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexHomeResolution {
    pub root: PathBuf,
    pub source: CodexHomeOrigin,
    pub display_path: String,
}

/// Inputs used when resolving a Codex home. Keeping these values explicit makes
/// resolution deterministic for callers and avoids process-environment races in
/// tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiscoveryEnv {
    pub explicit_root: Option<PathBuf>,
    pub codex_home_env: Option<PathBuf>,
    pub home_dir: Option<PathBuf>,
    pub userprofile_dir: Option<PathBuf>,
}

impl DiscoveryEnv {
    /// Read the process environment without touching any source files.
    pub fn from_process() -> Self {
        Self {
            explicit_root: None,
            codex_home_env: std::env::var_os("CODEX_HOME").map(PathBuf::from),
            home_dir: std::env::var_os("HOME").map(PathBuf::from),
            userprofile_dir: std::env::var_os("USERPROFILE").map(PathBuf::from),
        }
    }
}

/// Resolve a Codex home using explicit configuration, then environment values,
/// then the conventional home-directory fallbacks.
pub fn resolve_codex_home(env: &DiscoveryEnv) -> Result<CodexHomeResolution, CoreError> {
    let (root, source) = if let Some(root) = usable_directory(env.explicit_root.as_ref()) {
        (root.to_path_buf(), CodexHomeOrigin::Explicit)
    } else if let Some(root) = usable_directory(env.codex_home_env.as_ref()) {
        (root.to_path_buf(), CodexHomeOrigin::EnvVar)
    } else if let Some(root) = codex_directory(env.home_dir.as_ref()) {
        (root, CodexHomeOrigin::HomeFallback)
    } else if let Some(root) = codex_directory(env.userprofile_dir.as_ref()) {
        (root, CodexHomeOrigin::HomeFallback)
    } else {
        return Err(CoreError::not_found("<codex-home>"));
    };

    Ok(CodexHomeResolution {
        display_path: safe_path_display(&root),
        root,
        source,
    })
}

fn usable_directory(path: Option<&PathBuf>) -> Option<&Path> {
    let candidate = path?.as_path();
    if candidate.as_os_str().is_empty() {
        return None;
    }
    fs::metadata(candidate)
        .ok()
        .filter(|metadata| metadata.is_dir())
        .map(|_| candidate)
}

fn codex_directory(home: Option<&PathBuf>) -> Option<PathBuf> {
    let candidate = home?.join(".codex");
    fs::metadata(&candidate)
        .ok()
        .filter(|metadata| metadata.is_dir())
        .map(|_| candidate)
}

/// A source artifact type discovered under a Codex home.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceArtifactKind {
    RolloutJsonl,
    RolloutZstd,
    SessionIndex,
    StateSqlite,
    ThreadHistory,
}

/// Read-only metadata captured for one source artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredArtifact {
    pub path: PathBuf,
    pub relative_path: String,
    pub kind: SourceArtifactKind,
    pub file_key: String,
    pub size_bytes: u64,
    pub mtime_ns: u128,
}

/// The complete result of scanning one Codex home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryReport {
    pub root: PathBuf,
    pub codex_home_display: String,
    pub rollouts: Vec<DiscoveredArtifact>,
    pub session_index: Option<DiscoveredArtifact>,
    pub metadata_hints: Vec<DiscoveredArtifact>,
    pub warnings: Vec<String>,
}

/// Enumerate Codex source artifacts without opening or modifying their content.
pub fn discover_sources(root: &Path) -> Result<DiscoveryReport, CoreError> {
    let canonical_root = canonical_directory(root)?;
    let entries = read_directory(&canonical_root, "read discovery root")?;

    let mut sessions_dir = None;
    let mut archived_sessions_dir = None;
    let mut session_index_path = None;
    let mut metadata_paths = Vec::new();

    for entry in entries {
        let name = entry.file_name();
        let path = entry.path();
        if name == "sessions" {
            sessions_dir = Some(path);
        } else if name == "archived_sessions" {
            archived_sessions_dir = Some(path);
        } else if name == "session_index.jsonl" {
            session_index_path = Some(path);
        } else if name == "state_5.sqlite" {
            metadata_paths.push((path, SourceArtifactKind::StateSqlite));
        } else if name.to_string_lossy().starts_with("thread_history") {
            metadata_paths.push((path, SourceArtifactKind::ThreadHistory));
        }
    }

    let mut rollouts = Vec::new();
    let mut warnings = Vec::new();
    if let Some(sessions_dir) = sessions_dir {
        scan_rollouts_with_warnings(&canonical_root, &sessions_dir, &mut rollouts, &mut warnings)?;
    } else {
        warnings.push("sessions directory not found".to_owned());
    }
    if let Some(archived_sessions_dir) = archived_sessions_dir {
        scan_rollouts_with_warnings(
            &canonical_root,
            &archived_sessions_dir,
            &mut rollouts,
            &mut warnings,
        )?;
    }

    rollouts.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));

    let session_index = session_index_path
        .map(|path| artifact_from_path(&canonical_root, &path, SourceArtifactKind::SessionIndex))
        .transpose()?;

    let mut metadata_hints = metadata_paths
        .into_iter()
        .map(|(path, kind)| artifact_from_path(&canonical_root, &path, kind))
        .collect::<Result<Vec<_>, _>>()?;
    metadata_hints.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));

    let codex_home_display = safe_path_display(&canonical_root);
    Ok(DiscoveryReport {
        root: canonical_root,
        codex_home_display,
        rollouts,
        session_index,
        metadata_hints,
        warnings,
    })
}

fn canonical_directory(root: &Path) -> Result<PathBuf, CoreError> {
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| map_io("inspect discovery root", root, error))?;
    if metadata.file_type().is_symlink() {
        return Err(CoreError::invalid_argument(
            "discovery root symlinks are not allowed",
        ));
    }
    if !metadata.is_dir() {
        return Err(CoreError::invalid_argument(
            "discovery root must be a directory",
        ));
    }

    let canonical = fs::canonicalize(root)
        .map_err(|error| map_io("canonicalize discovery root", root, error))?;
    if !canonical.is_dir() {
        return Err(CoreError::invalid_argument(
            "discovery root must be a directory",
        ));
    }
    Ok(canonical)
}

fn read_directory(path: &Path, operation: &str) -> Result<Vec<DirEntry>, CoreError> {
    let entries = fs::read_dir(path).map_err(|error| map_io(operation, path, error))?;
    entries
        .collect::<Result<Vec<_>, io::Error>>()
        .map_err(|error| map_io(operation, path, error))
}

fn scan_rollouts_with_warnings(
    root: &Path,
    directory: &Path,
    output: &mut Vec<DiscoveredArtifact>,
    warnings: &mut Vec<String>,
) -> Result<(), CoreError> {
    let metadata = match fs::symlink_metadata(directory) {
        Ok(metadata) => metadata,
        Err(error) => {
            let mapped = map_io("inspect rollout directory", directory, error);
            if matches!(mapped, CoreError::PermissionDenied { .. }) {
                return Err(mapped);
            }
            warnings.push(format_warning(
                root,
                directory,
                "could not inspect directory",
            ));
            return Ok(());
        }
    };
    if metadata.file_type().is_symlink() {
        warnings.push(format_warning(root, directory, "skipped symlink source"));
        return Ok(());
    }
    if !metadata.is_dir() {
        warnings.push(format_warning(
            root,
            directory,
            "rollout source is not a directory",
        ));
        return Ok(());
    }

    let canonical_directory = match canonical_inside(root, directory, "rollout directory") {
        Ok(path) => path,
        Err(error @ CoreError::PermissionDenied { .. }) => return Err(error),
        Err(error) => {
            warnings.push(format!(
                "rollout directory skipped: {}",
                crate::redact::Redactor::redact_diagnostic_text(&error.to_string())
            ));
            return Ok(());
        }
    };
    let entries = match read_directory(&canonical_directory, "read rollout directory") {
        Ok(entries) => entries,
        Err(error @ CoreError::PermissionDenied { .. }) => return Err(error),
        Err(error) => {
            warnings.push(format!(
                "rollout directory skipped: {}",
                crate::redact::Redactor::redact_diagnostic_text(&error.to_string())
            ));
            return Ok(());
        }
    };
    for entry in entries {
        let path = entry.path();
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) => {
                let mapped = map_io("inspect rollout entry", &path, error);
                if matches!(mapped, CoreError::PermissionDenied { .. }) {
                    return Err(mapped);
                }
                warnings.push(format_warning(root, &path, "could not inspect entry"));
                continue;
            }
        };
        if metadata.file_type().is_symlink() {
            warnings.push(format_warning(root, &path, "skipped symlink source"));
            continue;
        }
        if metadata.is_dir() {
            scan_rollouts_with_warnings(root, &path, output, warnings)?;
        } else if metadata.is_file() {
            let kind = rollout_kind(&path);
            if let Some(kind) = kind {
                match artifact_from_path(root, &path, kind) {
                    Ok(artifact) => output.push(artifact),
                    Err(error @ CoreError::PermissionDenied { .. }) => return Err(error),
                    Err(error) => warnings.push(format!(
                        "rollout file skipped: {}",
                        crate::redact::Redactor::redact_diagnostic_text(&error.to_string())
                    )),
                }
            }
        }
    }
    Ok(())
}

fn format_warning(root: &Path, path: &Path, reason: &str) -> String {
    let relative = path
        .strip_prefix(root)
        .map(|value| value.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| "<outside-root>".to_owned());
    let redacted_path = crate::redact::Redactor::redact_path_display_lossy(&relative);
    let redacted_reason = crate::redact::Redactor::redact_diagnostic_text(reason);
    format!("{redacted_path}: {redacted_reason}")
}

fn rollout_kind(path: &Path) -> Option<SourceArtifactKind> {
    let name = path.file_name()?.to_string_lossy();
    if name.ends_with(".jsonl.zst") {
        Some(SourceArtifactKind::RolloutZstd)
    } else if name.ends_with(".jsonl") {
        Some(SourceArtifactKind::RolloutJsonl)
    } else {
        None
    }
}

fn artifact_from_path(
    root: &Path,
    path: &Path,
    kind: SourceArtifactKind,
) -> Result<DiscoveredArtifact, CoreError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| map_io("inspect source artifact", path, error))?;
    if metadata.file_type().is_symlink() {
        return Err(CoreError::invalid_argument("symlink source is not allowed"));
    }
    if !metadata.is_file() {
        return Err(CoreError::invalid_argument(
            "source artifact must be a file",
        ));
    }

    let canonical = canonical_inside(root, path, "source artifact")?;
    let relative = canonical
        .strip_prefix(root)
        .map_err(|_| CoreError::invalid_argument("source artifact escapes discovery root"))?;
    let relative_path = normalized_relative_path(relative)?;
    let mtime_ns = modified_time_ns(&metadata, path)?;
    let file_key = file_key(&relative_path, &metadata, mtime_ns);

    Ok(DiscoveredArtifact {
        path: canonical,
        relative_path,
        kind,
        file_key,
        size_bytes: metadata.len(),
        mtime_ns,
    })
}

fn canonical_inside(root: &Path, path: &Path, label: &str) -> Result<PathBuf, CoreError> {
    let canonical =
        fs::canonicalize(path).map_err(|error| map_io("canonicalize source", path, error))?;
    if !canonical.starts_with(root) {
        return Err(CoreError::invalid_argument(format!(
            "{label} escapes discovery root"
        )));
    }
    Ok(canonical)
}

fn normalized_relative_path(path: &Path) -> Result<String, CoreError> {
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::RootDir))
    {
        return Err(CoreError::invalid_argument(
            "source artifact has an invalid relative path",
        ));
    }
    Ok(path.to_string_lossy().replace('\\', "/"))
}

fn modified_time_ns(metadata: &Metadata, path: &Path) -> Result<u128, CoreError> {
    let modified = metadata
        .modified()
        .map_err(|error| map_io("read source mtime", path, error))?;
    let duration = modified.duration_since(UNIX_EPOCH).map_err(|error| {
        CoreError::io(
            "read source mtime",
            path,
            io::Error::new(io::ErrorKind::InvalidData, error),
        )
    })?;
    Ok(duration.as_nanos())
}

fn file_key(relative_path: &str, metadata: &Metadata, mtime_ns: u128) -> String {
    let mut hash = 0xcbf29ce484222325_u64;
    hash_bytes(&mut hash, relative_path.as_bytes());
    hash_u64(&mut hash, metadata.len());
    hash_u128(&mut hash, mtime_ns);

    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;

        hash_u64(&mut hash, metadata.dev());
        hash_u64(&mut hash, metadata.ino());
    }

    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;

        hash_u64(&mut hash, u64::from(metadata.file_attributes()));
        hash_u64(&mut hash, metadata.creation_time());
        hash_u64(&mut hash, metadata.last_write_time());
    }

    format!("fnv1a-{hash:016x}")
}

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash = (*hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
    }
}

fn hash_u64(hash: &mut u64, value: u64) {
    hash_bytes(hash, &value.to_le_bytes());
}

fn hash_u128(hash: &mut u64, value: u128) {
    hash_bytes(hash, &value.to_le_bytes());
}

fn map_io(operation: &str, path: &Path, error: io::Error) -> CoreError {
    match error.kind() {
        io::ErrorKind::NotFound => CoreError::not_found(path),
        io::ErrorKind::PermissionDenied => CoreError::permission_denied(path),
        _ => CoreError::io(operation, path, error),
    }
}

/// Resolve an arbitrary path using strict canonicalization of the path or its longest existing
/// non-symlink ancestor. Errors on broken symlinks or unresolvable paths instead of falling back.
fn resolve_canonical_with_ancestor(path: &Path) -> Result<PathBuf, CoreError> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| map_io("read working directory", path, error))?
            .join(path)
    };
    let mut current = Some(absolute.as_path());
    let mut suffix = Vec::new();
    let base = loop {
        let Some(candidate) = current else {
            return Err(CoreError::invalid_argument(
                "cannot resolve path against an existing root",
            ));
        };
        if let Ok(meta) = fs::symlink_metadata(candidate) {
            if meta.file_type().is_symlink() {
                // Canonicalize symlink directly; broken symlinks fail instead of falling back.
                let resolved = fs::canonicalize(candidate)
                    .map_err(|error| map_io("canonicalize symlink", candidate, error))?;
                let mut combined = resolved;
                for part in suffix.into_iter().rev() {
                    combined.push(part);
                }
                return normalize_clean_components(&combined);
            }
            let canonical = fs::canonicalize(candidate)
                .map_err(|error| map_io("canonicalize path", candidate, error))?;
            break canonical;
        }
        let Some(name) = candidate.file_name() else {
            return Err(CoreError::io(
                "inspect path ancestor",
                candidate,
                io::Error::from(io::ErrorKind::NotFound),
            ));
        };
        suffix.push(name.to_os_string());
        current = candidate.parent();
    };
    let mut combined = base;
    for part in suffix.into_iter().rev() {
        combined.push(part);
    }
    normalize_clean_components(&combined)
}

fn normalize_clean_components(path: &Path) -> Result<PathBuf, CoreError> {
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !clean.pop() {
                    return Err(CoreError::invalid_argument("invalid parent path traversal"));
                }
            }
            Component::Normal(seg) => {
                #[cfg(target_os = "windows")]
                clean.push(seg.to_string_lossy().to_ascii_lowercase());
                #[cfg(not(target_os = "windows"))]
                clean.push(seg);
            }
            other => {
                #[cfg(target_os = "windows")]
                clean.push(other.as_os_str().to_string_lossy().to_ascii_lowercase());
                #[cfg(not(target_os = "windows"))]
                clean.push(other);
            }
        }
    }
    Ok(clean)
}

/// Reject database, application data, or export paths located inside `codex_home`.
pub fn ensure_outside_codex_home(candidate: &Path, codex_home: &Path) -> Result<(), CoreError> {
    let candidate_norm = resolve_canonical_with_ancestor(candidate)?;
    let home_norm = resolve_canonical_with_ancestor(codex_home)?;
    if candidate_norm == home_norm || candidate_norm.starts_with(&home_norm) {
        return Err(CoreError::invalid_argument(
            "application data, index, and export paths must stay outside CODEX_HOME",
        ));
    }
    Ok(())
}

/// Open an existing regular file strictly read-only after rejecting symlinks and optional root escape.
pub fn open_confined_regular_file(
    path: &Path,
    confined_root: Option<&Path>,
) -> Result<File, CoreError> {
    let pre_meta =
        fs::symlink_metadata(path).map_err(|error| map_io("inspect source file", path, error))?;
    if pre_meta.file_type().is_symlink() || !pre_meta.is_file() {
        return Err(CoreError::invalid_argument(
            "source file must be a regular non-symlink file",
        ));
    }
    let target_to_open = if let Some(root) = confined_root {
        let root_meta = fs::symlink_metadata(root)
            .map_err(|error| map_io("inspect source root", root, error))?;
        if root_meta.file_type().is_symlink() || !root_meta.is_dir() {
            return Err(CoreError::invalid_argument(
                "codex_home root must be a non-symlink directory",
            ));
        }
        let canonical_root = fs::canonicalize(root)
            .map_err(|error| map_io("canonicalize source root", root, error))?;
        // Check EVERY segment of the caller-supplied path below `root` (or `canonical_root`
        // if callers already canonicalized `root`) BEFORE resolving symlinks, so an internal
        // symlink such as `CODEX_HOME/link/file` cannot pass via canonical target match.
        let (walk_base, rel_original) = if let Ok(rel) = path.strip_prefix(root) {
            (root, rel)
        } else if let Ok(rel) = path.strip_prefix(&canonical_root) {
            (canonical_root.as_path(), rel)
        } else {
            return Err(CoreError::invalid_argument(
                "source file escapes CODEX_HOME",
            ));
        };
        let mut walked = walk_base.to_path_buf();
        for component in rel_original.components() {
            match component {
                Component::Normal(part) => {
                    walked.push(part);
                    let seg_meta = fs::symlink_metadata(&walked)
                        .map_err(|error| map_io("inspect source segment", &walked, error))?;
                    if seg_meta.file_type().is_symlink() {
                        return Err(CoreError::invalid_argument(
                            "symlink segment in source path is not allowed",
                        ));
                    }
                }
                Component::CurDir => {}
                _ => {
                    return Err(CoreError::invalid_argument(
                        "invalid relative component in source file path",
                    ))
                }
            }
        }
        let canonical_file = fs::canonicalize(path)
            .map_err(|error| map_io("canonicalize source file", path, error))?;
        if !canonical_file.starts_with(&canonical_root) {
            return Err(CoreError::invalid_argument(
                "source file escapes CODEX_HOME",
            ));
        }
        canonical_file
    } else {
        fs::canonicalize(path).map_err(|error| map_io("canonicalize source file", path, error))?
    };

    let file = File::open(&target_to_open)
        .map_err(|error| map_io("open source file", &target_to_open, error))?;
    let opened_meta = file
        .metadata()
        .map_err(|error| map_io("inspect opened source file", &target_to_open, error))?;
    if !opened_meta.is_file() {
        return Err(CoreError::invalid_argument(
            "opened source target is not a regular file",
        ));
    }
    let post_meta =
        fs::symlink_metadata(path).map_err(|error| map_io("recheck source file", path, error))?;
    if post_meta.file_type().is_symlink() {
        return Err(CoreError::invalid_argument(
            "source file became a symlink during open",
        ));
    }
    Ok(file)
}

#[cfg(test)]
mod unit_tests {
    use super::format_warning;
    use std::path::Path;

    #[test]
    fn format_warning_redacts_emails_uuids_and_tokens_in_relative_paths() {
        let root = Path::new("/tmp/codex-home");
        let path = root.join(format!(
            "sessions/dev@example.com/0195a1b2-7c8d-7000-8000-abcdef012345/{}test01234567.jsonl",
            concat!("sk-", "live")
        ));
        let warning = format_warning(
            root,
            &path,
            "skipped for owner@example.com 0123456789abcdef0123456789abcdef",
        );
        assert!(!warning.contains("dev@example.com"));
        assert!(!warning.contains("owner@example.com"));
        assert!(!warning.contains("0195a1b2-7c8d-7000-8000-abcdef012345"));
        assert!(!warning.contains("0123456789abcdef0123456789abcdef"));
        assert!(!warning.contains(concat!("sk-", "live")));
    }
}
