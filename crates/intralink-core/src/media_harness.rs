//! Standalone tests: rustc --edition=2024 --test -D warnings src/media_harness.rs
//! Compiles the actual protocol and media modules without Cargo or serde.
#![forbid(unsafe_code)]

extern crate self as intralink_core;

pub mod adaptive;
pub mod calibration;
pub mod canvas;
pub mod capabilities;
pub mod desktop;
pub mod h264;
pub mod host_calibration;
pub mod input;
pub mod input_layout;
pub mod media;
pub mod journal;
pub mod network;
pub mod overview;
pub mod pacing;
pub mod portable_motion;
pub mod presentation;
pub mod profile_limits;
pub mod quality;
pub mod resources;
pub mod telemetry;
pub mod yuv;
pub mod workspace;

#[cfg(test)]
#[path = "../../../apps/intralink/src/desktop/overview.rs"]
mod viewer_overview;
