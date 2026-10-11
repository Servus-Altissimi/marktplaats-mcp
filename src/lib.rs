//! Marktplaats and 2dehands search as an MCP server.

mod error;
mod fetch;
mod platform;
pub use error::Error;
pub use fetch::{Fetch, Http};
pub use platform::Platform;
