use std::fmt;

/// Failure of an upstream call or of reading its response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No response: DNS, TLS, connection or timeout.
    Transport(String),
    /// A response with a non-2xx status.
    Status(u16),
    /// A 2xx response that is not the expected shape.
    Parse(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Transport(e) => write!(f, "request failed: {e}"),
            Error::Status(status) => write!(f, "upstream returned HTTP {status}"),
            Error::Parse(e) => write!(f, "unexpected upstream response: {e}"),
        }
    }
}

impl std::error::Error for Error {}
