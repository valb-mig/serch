pub mod address;
pub mod file;
pub mod history;
pub mod rest;
pub mod server;
pub mod session;
pub mod suggest;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
