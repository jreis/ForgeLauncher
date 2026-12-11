use serde::Serialize;
use thiserror::Error;

/// Application error type surfaced to the UI and logs.
#[derive(Debug, Error)]
#[allow(dead_code)] // Provider/Search/Other reserved for future providers and IPC.
pub enum AppError {
    #[error("configuration error: {0}")]
    Config(String),

    #[error("provider error: {0}")]
    Provider(String),

    #[error("search error: {0}")]
    Search(String),

    #[error("history error: {0}")]
    History(String),

    #[error("execution error: {0}")]
    Execution(String),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("{0}")]
    Other(String),
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
