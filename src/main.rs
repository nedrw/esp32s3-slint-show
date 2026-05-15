// ── Shared app logic (UI creation, callbacks) ──
mod app;

// ── Conditional backend modules ──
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
