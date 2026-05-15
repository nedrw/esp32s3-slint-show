fn main() {
    // ESP-IDF sysenv — only for ESP32 target
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "espidf" {
        embuild::espidf::sysenv::output();
    }

    // Compile .slint UI files — shared across both targets
    slint_build::compile("ui/app.slint").unwrap();
}
