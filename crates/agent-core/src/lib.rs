//! Shared domain model and errors for the Agent Session Viewer.

pub mod error;
pub mod model;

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
