//! Platform-independent ECAM logic: what the system looks like ([`Snapshot`]),
//! what is wrong with it ([`Monitor`]) and how to draw both ([`scene`]).
#![forbid(unsafe_code)]

pub mod alerts;
pub mod config;
pub mod demo;
mod desktop;
mod palette;
pub mod phone;
mod roles;
pub mod scene;
pub mod snapshot;

pub use alerts::{Action, Alert, Level, Monitor, Page};
pub use config::Config;
pub use palette::Rgba;
pub use roles::{Role, roles};
pub use scene::{Scene, TextRun, Vertex, View};
pub use snapshot::*;
