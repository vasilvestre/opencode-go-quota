//! Core of the OpenCode Go quota app: the usage API client and the credential lookup.
//!
//! The crate knows about the OpenCode Go endpoint and the local OpenCode data files only, so it
//! builds and tests without the user interface.

pub mod api;
pub mod creds;
