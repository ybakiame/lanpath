//! lanpath-panel-core — Core process management abstraction for sing-box.

pub mod installer;
mod lifecycle;
pub mod manager;
pub mod supervisor;

pub use installer::*;
pub use manager::*;
pub use supervisor::*;
