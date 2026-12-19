//! Local-network host server: TLS/TCP control channel, pairing, session registry
//! and mDNS advertisement.

pub mod framing;
pub mod identity;
pub mod media;
pub mod server;

#[cfg(test)]
mod tests;

pub use server::{
    ClientView, HostCommand, ServerConfig, ServerHandle, ServerUiState, start_server,
};
