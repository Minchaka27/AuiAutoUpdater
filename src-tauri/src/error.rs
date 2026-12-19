use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("{0}")]
    InvalidInput(String),
    #[error("File error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid ZIP archive: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("Invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Network error: {0}")]
    Network(String),
}

pub type CoreResult<T> = Result<T, CoreError>;

pub fn invalid<T>(message: impl Into<String>) -> CoreResult<T> {
    Err(CoreError::InvalidInput(message.into()))
}
