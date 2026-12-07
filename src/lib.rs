pub mod audio;
pub mod config;
pub mod input;
pub mod mapping;
pub mod mascot;
pub mod midi;
pub mod music;
pub mod runtime;
pub mod telemetry;
pub mod ui;

pub use audio::{AudioCapture, NoteEvent, PitchConfig, PitchDetector};
pub use config::{Profile, Settings};
pub use mapping::{Action, ActionType, InputSink, MappingEngine};
pub use music::{BassString, FretPosition, Note, STANDARD_BASS};
pub use runtime::{HubRuntime, UiSnapshot};
