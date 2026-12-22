use std::future::Future;

use tokio::sync::mpsc;

/// An open Speaker Link.
#[derive(Debug)]
pub struct Connection {
    /// Lower-case UUID of the Speaker's ConneX control service.
    pub service: String,
    /// Raw notification chunks. The channel closes when the link drops.
    pub notifications: mpsc::Receiver<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkError {
    NotFound,
    Failed(String),
}

impl std::fmt::Display for LinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LinkError::NotFound => f.write_str("no Speaker found"),
            LinkError::Failed(reason) => write!(f, "Speaker Link failed: {reason}"),
        }
    }
}

impl std::error::Error for LinkError {}

/// The app's control connection to a Speaker. The platform layer implements it over Bluetooth LE.
pub trait SpeakerLink: Send {
    /// Finds a Speaker and opens the link. The future may be dropped half way; `close` must then
    /// still clean up.
    fn open(&mut self) -> impl Future<Output = Result<Connection, LinkError>> + Send;
    fn send(&mut self, frame: &[u8]) -> impl Future<Output = Result<(), LinkError>> + Send;
    fn close(&mut self) -> impl Future<Output = ()> + Send;
}
