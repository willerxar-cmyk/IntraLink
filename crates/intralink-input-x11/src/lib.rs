//! Native, consented X11 input boundary. No global hooks or privileged access.
#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]

mod capture;
pub use capture::NativeCapture;
mod client_panel;
pub use client_panel::{ClientDetails, ClientGrant, ClientPanel, Lane, Selection, Status};
mod entry_portal;
pub use entry_portal::PortalStyle;
mod geometry;
pub use geometry::{DisplayObservation, observe_primary};

mod indicator;
mod keyboard;
mod native;

pub use native::NativeInput;

mod source;
mod source_roster;
mod source_visual;
pub use source::{Pad, PadEvent, Poll};
pub use source_roster::{DeviceState, DeviceStatus};
