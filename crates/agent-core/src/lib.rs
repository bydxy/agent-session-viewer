//! Shared core engine for the Agent Session Viewer.

pub mod discovery;
pub mod error;
pub mod export;
pub mod index;
pub mod model;
pub mod parser;
pub mod redact;
pub mod stats;
pub mod watcher;

#[cfg(test)]
mod tests {
    use super::model::{CompatibilityStatus, EventStatus};

    #[test]
    fn frozen_status_values_are_exported() {
        assert_eq!(
            CompatibilityStatus::ParseError,
            CompatibilityStatus::ParseError
        );
        assert_eq!(EventStatus::Retry, EventStatus::Retry);
    }
}
