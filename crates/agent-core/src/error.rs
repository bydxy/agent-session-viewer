use std::path::Path;

use thiserror::Error;

/// Domain errors returned by the core engine.
///
/// User-controlled paths are accepted through the constructors in this module.
/// Those constructors reduce absolute paths to the stable `<path>` marker before
/// an error can cross the core boundary.
#[derive(Debug, Error)]
pub enum CoreError {
    /// A read or other file operation failed.
    #[error("I/O operation {operation} failed for {path_display}")]
    Io {
        /// The operation being attempted, such as `read` or `scan`.
        operation: String,
        /// A redacted path suitable for display outside the core.
        path_display: String,
        /// The original operating-system error for programmatic inspection.
        #[source]
        source: std::io::Error,
    },
    /// The current process is not allowed to access a source.
    #[error("permission denied for {path_display}")]
    PermissionDenied {
        /// A redacted path suitable for display outside the core.
        path_display: String,
    },
    /// A requested source or record does not exist.
    #[error("source not found at {path_display}")]
    NotFound {
        /// A redacted path suitable for display outside the core.
        path_display: String,
    },
    /// A JSON record could not be decoded.
    #[error("JSON error: {source}")]
    Json {
        /// The decoder error, retained as the source of this domain error.
        #[source]
        source: serde_json::Error,
    },
    /// A compressed source could not be decoded.
    #[error("compression error: {message}")]
    Compression {
        /// A safe, human-readable failure description.
        message: String,
    },
    /// The local index database returned an error.
    #[error("database error: {message}")]
    Database {
        /// A safe, human-readable failure description.
        message: String,
    },
    /// A caller supplied an argument outside the public contract.
    #[error("invalid argument: {message}")]
    InvalidArgument {
        /// A safe, human-readable failure description.
        message: String,
    },
    /// Redaction could not produce a safe representation.
    #[error("redaction failed: {message}")]
    RedactionFailed {
        /// A safe, human-readable failure description.
        message: String,
    },
}

impl CoreError {
    /// Construct an I/O error while masking an absolute source path.
    pub fn io(
        operation: impl Into<String>,
        path: impl AsRef<Path>,
        source: std::io::Error,
    ) -> Self {
        Self::Io {
            operation: mask_text(operation.into()),
            path_display: safe_path_display(path),
            source,
        }
    }

    /// Construct a permission error while masking an absolute source path.
    pub fn permission_denied(path: impl AsRef<Path>) -> Self {
        Self::PermissionDenied {
            path_display: safe_path_display(path),
        }
    }

    /// Construct a not-found error while masking an absolute source path.
    pub fn not_found(path: impl AsRef<Path>) -> Self {
        Self::NotFound {
            path_display: safe_path_display(path),
        }
    }

    /// Wrap a JSON decoder error.
    pub fn json(source: serde_json::Error) -> Self {
        Self::Json { source }
    }

    /// Construct a compression error from a safe description.
    pub fn compression(message: impl Into<String>) -> Self {
        Self::Compression {
            message: mask_text(message.into()),
        }
    }

    /// Construct a database error from a safe description.
    pub fn database(message: impl Into<String>) -> Self {
        Self::Database {
            message: mask_text(message.into()),
        }
    }

    /// Construct an invalid-argument error from a safe description.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::InvalidArgument {
            message: mask_text(message.into()),
        }
    }

    /// Construct a redaction failure without re-entering redactor initialization.
    pub fn redaction_failed(message: impl Into<String>) -> Self {
        Self::RedactionFailed {
            message: mask_embedded_paths(&message.into()),
        }
    }
}

/// Return a display-safe path. Absolute paths are deliberately collapsed to a
/// marker, and relative segments still scrub emails, secrets, and UUIDs.
pub fn safe_path_display(path: impl AsRef<Path>) -> String {
    let path = path.as_ref().to_string_lossy();
    if looks_absolute(&path) {
        "<path>".to_owned()
    } else {
        crate::redact::Redactor::redact_path_display_lossy(&path)
    }
}

fn mask_text(value: String) -> String {
    let path_masked = if looks_absolute(&value) {
        "<path>".to_owned()
    } else {
        mask_embedded_paths(&value)
    };
    crate::redact::Redactor::redact_diagnostic_text(&path_masked)
}

fn mask_embedded_paths(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut output = String::with_capacity(value.len());
    let mut index = 0;
    while index < bytes.len() {
        if is_windows_path_start(bytes, index) {
            output.push_str("<path>");
            index = path_end(bytes, index);
            continue;
        }
        if is_unix_path_start(bytes, index) {
            output.push_str("<path>");
            index = path_end(bytes, index);
            continue;
        }
        let next = value[index..].chars().next();
        if let Some(character) = next {
            output.push(character);
            index += character.len_utf8();
        } else {
            break;
        }
    }
    output
}

fn is_windows_path_start(bytes: &[u8], index: usize) -> bool {
    if index + 2 >= bytes.len() || !bytes[index].is_ascii_alphabetic() {
        return false;
    }
    bytes[index + 1] == b':' && (bytes[index + 2] == b'\\' || bytes[index + 2] == b'/')
}

fn is_unix_path_start(bytes: &[u8], index: usize) -> bool {
    if bytes[index] != b'/' || index + 1 >= bytes.len() || bytes[index + 1] == b'/' {
        return false;
    }
    index == 0 || bytes[index - 1].is_ascii_whitespace() || b"([{'\"=".contains(&bytes[index - 1])
}

fn path_end(bytes: &[u8], start: usize) -> usize {
    let mut index = start;
    while index < bytes.len()
        && !bytes[index].is_ascii_whitespace()
        && !b"'\"),;]}".contains(&bytes[index])
    {
        index += 1;
    }
    index
}

fn looks_absolute(value: &str) -> bool {
    let bytes = value.as_bytes();
    if value.starts_with('/') || value.starts_with("\\\\") {
        return true;
    }

    bytes.len() >= 3
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
        && bytes[0].is_ascii_alphabetic()
}

#[cfg(test)]
mod tests {
    use super::{safe_path_display, CoreError};

    #[test]
    fn io_error_masks_absolute_path() {
        let error = CoreError::io(
            "read",
            r"C:\Users\<USER_HOME>\.codex\sessions\rollout.jsonl",
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                r"C:\Users\<USER_HOME>\.codex\sessions\rollout.jsonl",
            ),
        );
        let display = error.to_string();
        assert!(!display.contains(r"C:\Users\<USER_HOME>"));
        assert!(display.contains("<path>"));
    }

    #[test]
    fn path_helpers_keep_relative_identifiers() {
        assert_eq!(
            safe_path_display("sessions/rollout.jsonl"),
            "sessions/rollout.jsonl"
        );
        assert_eq!(safe_path_display(r"C:\private\rollout.jsonl"), "<path>");
        assert_eq!(safe_path_display(r"\\server\share\rollout.jsonl"), "<path>");
    }

    #[test]
    fn permission_and_not_found_errors_mask_paths() {
        let permission = CoreError::permission_denied(r"C:\Users\<USER_HOME>\sessions");
        let not_found = CoreError::not_found(r"/home/<USER_HOME>/.codex");
        assert_eq!(permission.to_string(), "permission denied for <path>");
        assert_eq!(not_found.to_string(), "source not found at <path>");
    }

    #[test]
    fn contextual_errors_use_their_safe_messages() {
        assert_eq!(
            CoreError::compression("decoder reached end of input").to_string(),
            "compression error: decoder reached end of input"
        );
        assert_eq!(
            CoreError::invalid_argument(r"C:\private\input").to_string(),
            "invalid argument: <path>"
        );
        let database = CoreError::database(r"failed to open C:\private\index.sqlite");
        assert_eq!(
            database.to_string(),
            "database error: failed to open <path>"
        );
    }

    #[test]
    fn json_error_retains_source() {
        let source =
            serde_json::from_str::<serde_json::Value>("{").expect_err("fixture is invalid");
        let error = CoreError::json(source);
        assert!(error.to_string().starts_with("JSON error:"));
        assert!(std::error::Error::source(&error).is_some());
    }
}
