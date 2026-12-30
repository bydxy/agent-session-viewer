//! Read-only discovery of Codex source artifacts under `CODEX_HOME`.

use std::fs::{self, DirEntry, Metadata};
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
    let (root, source) = if let Some(root) = usable_path(env.explicit_root.as_ref()) {
        (root.to_path_buf(), CodexHomeOrigin::Explicit)
    } else if let Some(root) = usable_path(env.codex_home_env.as_ref()) {
        (root.to_path_buf(), CodexHomeOrigin::EnvVar)
    } else if let Some(home) = usable_path(env.home_dir.as_ref()) {
        (home.join(".codex"), CodexHomeOrigin::HomeFallback)
    } else if let Some(profile) = usable_path(env.userprofile_dir.as_ref()) {
        (profile.join(".codex"), CodexHomeOrigin::HomeFallback)
    } else {
        return Err(CoreError::not_found("<codex-home>"));
    };

    Ok(CodexHomeResolution {
        display_path: safe_path_display(&root),
        root,
        source,
    })
}

fn usable_path(path: Option<&PathBuf>) -> Option<&Path> {
    path.filter(|candidate| !candidate.as_os_str().is_empty())
        .map(PathBuf::as_path)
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
    let mut session_index_path = None;
    let mut metadata_paths = Vec::new();

    for entry in entries {
        let name = entry.file_name();
        let path = entry.path();
        if name == "sessions" {
            sessions_dir = Some(path);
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
        scan_rollouts(&canonical_root, &sessions_dir, &mut rollouts)?;
    } else {
        warnings.push("sessions directory not found".to_owned());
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

fn scan_rollouts(
    root: &Path,
    directory: &Path,
    output: &mut Vec<DiscoveredArtifact>,
) -> Result<(), CoreError> {
    let metadata = fs::symlink_metadata(directory)
        .map_err(|error| map_io("inspect sessions directory", directory, error))?;
    if metadata.file_type().is_symlink() {
        return Err(CoreError::invalid_argument("symlink source is not allowed"));
    }
    if !metadata.is_dir() {
        return Err(CoreError::invalid_argument("sessions must be a directory"));
    }

    let canonical_directory = canonical_inside(root, directory, "sessions directory")?;
    for entry in read_directory(&canonical_directory, "read sessions directory")? {
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| map_io("inspect sessions entry", &path, error))?;
        if metadata.file_type().is_symlink() {
            return Err(CoreError::invalid_argument("symlink source is not allowed"));
        }
        if metadata.is_dir() {
            scan_rollouts(root, &path, output)?;
        } else if metadata.is_file() {
            let kind = rollout_kind(&path);
            if let Some(kind) = kind {
                output.push(artifact_from_path(root, &path, kind)?);
            }
        }
    }
    Ok(())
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
