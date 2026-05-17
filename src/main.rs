// ── ESP32 target: no_std + alloc, PC target: standard std ──
#![cfg_attr(target_os = "espidf", no_std)]

#[cfg(target_os = "espidf")]
extern crate alloc;

// ── Shared app logic (UI creation, callbacks) ──
mod app;

// ── Conditional modules ──
#[cfg(target_os = "espidf")]
mod hardware;

#[cfg(not(target_os = "espidf"))]
mod pc_backend;

#[cfg(target_os = "espidf")]
mod esp_backend;

fn main() {
    #[cfg(not(target_os = "espidf"))]
    pc_backend::run();

    #[cfg(target_os = "espidf")]
    esp_backend::run();
}
