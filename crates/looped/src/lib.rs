//! The looped application. `main.rs` only starts it, so that tests can drive it too.

pub mod app;
pub mod audio;
pub mod beats;
mod channel;
pub mod console;
mod covers;
pub mod database;
mod deck;
pub mod desktop;
mod effects;
mod fader;
mod icons;
mod jog;
mod key;
mod keyboard;
mod knob;
pub mod library;
pub mod loader;
pub mod loudness;
mod meter;
mod pads;
mod pickup;
pub mod points;
pub mod preferences;
pub mod prelisten;
pub mod recorder;
pub mod sampler;
pub mod serato_tags;
pub mod settings;
pub mod sounds;
pub mod style;
mod tempo;
pub mod updates;
mod waveform;
pub mod waveform_view;
mod wheel;

/// In development builds, aborts if the audio thread allocates or frees memory.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOCATOR: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;
