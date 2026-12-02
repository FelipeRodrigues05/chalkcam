// Domain error types.

/// Errors that can occur when applying commands to a Scene.
#[derive(Debug, thiserror::Error)]
pub enum SceneError {
    /// The command is not valid in the current state.
    #[error("invalid command: {0}")]
    InvalidCommand(String),
}
