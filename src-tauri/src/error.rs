#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Network error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("{0}")]
    Tauri(#[from] tauri::Error),
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("{0}")]
    Sqlite(#[from] tauri_plugin_7otion_sqlite::Error),
    #[error("Couldn't move to the Recycle Bin: {}", trash_reason(.0))]
    Trash(#[from] trash::Error),
    #[error("Image error: {0}")]
    Image(#[from] image::ImageError),
    #[error("Unexpected data: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Not a valid TOML file: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("Archive error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("Archive error: {0}")]
    SevenZip(#[from] sevenz_rust2::Error),
    #[error("Archive error: {0}")]
    Rar(#[from] unrar::error::UnrarError),
    #[error("Couldn't open the log file: {0}")]
    Log(#[from] tracing_appender::rolling::InitError),
    #[error("Couldn't write the cache: {0}")]
    Cache(#[from] rmp_serde::encode::Error),
    #[error("{0}")]
    Opener(#[from] tauri_plugin_opener::Error),
    #[error("{0}")]
    WebSocket(#[from] tokio_tungstenite::tungstenite::Error),
    #[error("{0}")]
    Custom(String),
    #[error("{0}")]
    Transient(String),
}

impl AppError {
    pub fn from_status(status: reqwest::StatusCode, message: String) -> Self {
        let is_transient = status.is_server_error()
            || matches!(
                status,
                reqwest::StatusCode::TOO_MANY_REQUESTS | reqwest::StatusCode::REQUEST_TIMEOUT
            );
        if is_transient {
            Self::Transient(message)
        } else {
            Self::Custom(message)
        }
    }

    pub fn is_transient(&self) -> bool {
        matches!(self, Self::Http(_) | Self::Transient(_))
    }
}

impl serde::Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

/// The crate's own message is its debug output.
fn trash_reason(error: &trash::Error) -> String {
    match error {
        trash::Error::Os { description, .. } | trash::Error::Unknown { description } => {
            description.clone()
        }
        other => other.to_string(),
    }
}
