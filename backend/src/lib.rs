//! Platform-independent local storage. The future Tauri host supplies its app data directory.
pub mod backup;
pub mod builtin;
pub mod database;
mod images;
pub mod management;
pub mod quantity;
pub mod records;
pub mod service;
