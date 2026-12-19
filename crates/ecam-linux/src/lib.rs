//! Linux front end of the ECAM core: reads sysfs and procfs on a background
//! thread and exposes the result to the Plasma plugin through a C interface.

mod engine;
mod ffi;
mod gpu;
mod nvml;
mod sampler;
mod source;

pub use engine::{Engine, Place, ScreenId};
pub use sampler::Sampler;
