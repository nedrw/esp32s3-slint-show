use core::time::Duration;

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel};
use slint::platform::{Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::PhysicalPosition;

mod hardware;
use hardware::{Display, Touch, TouchEvent};

use crate::app;

// ── ESP32 Platform ──

struct EspPlatform {
    window: alloc::rc::Rc<MinimalSoftwareWindow>,
}

impl EspPlatform {
    fn new() -> Self {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
        Self {
            window: alloc::rc::Rc::new(window),
        }
    }

    fn window(&self) -> alloc::rc::Rc<MinimalSoftwareWindow> {
        self.window.clone()
    }
}

impl Platform for EspPlatform {
    fn create_window_adapter(
        &self,
    ) -> Result<alloc::rc::Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }

    fn duration_since_start(&self) -> Duration {
        Duration::from_micros(unsafe { esp_idf_sys::esp_timer_get_time() } as u64)
    }
}

// ── Touch → Slint event dispatch ──

fn dispatch_touch(sw: &MinimalSoftwareWindow, event: TouchEvent) {
    match event {
        TouchEvent::Down { x, y } => {
            sw.dispatch_event(WindowEvent::PointerPressed {
                position: PhysicalPosition::new(x as i32, y as i32),
                button: PointerEventButton::Left,
            });
        }
        TouchEvent::Move { x, y } => {
            sw.dispatch_event(WindowEvent::PointerMoved {
                position: PhysicalPosition::new(x as i32, y as i32),
            });
        }
        TouchEvent::Up => {
            sw.dispatch_event(WindowEvent::PointerReleased {
                position: PhysicalPosition::new(0, 0),
                button: PointerEventButton::Left,
            });
        }
    }
}

// ── Entry Point ──

pub fn run() {
    // 1. Initialize ESP-IDF
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    log::info!("ESP32-S3 Slint Show — booting...");

    // 2. Initialize hardware peripherals
    let peripherals = esp_idf_hal::peripherals::Peripherals::take().unwrap();
    let pins = peripherals.pins;

    // ── ST7796 Display (SPI2) ──
    let mut display = Display::new(
        peripherals.spi2,
        pins.gpio12, // SCLK
        pins.gpio11, // MOSI
        pins.gpio10, // CS
        pins.gpio13, // DC
        pins.gpio9,  // RST
        pins.gpio6,  // BL (backlight)
    )
    .expect("ST7796 init failed");
    log::info!("Display initialized.");

    // ── FT6336 Touch (I2C2) ──
    // Adjust peripheral to i2c1 if using different I2C bus
    let mut touch = Touch::new(
        peripherals.i2c2,
        pins.gpio4, // SDA
        pins.gpio5, // SCL
    )
    .expect("FT6336 init failed");
    log::info!("Touch initialized.");

    // 3. Create Slint platform & UI
    let platform = EspPlatform::new();
    let sw = platform.window();
    slint::platform::set_platform(Box::new(platform)).expect("Failed to set Slint platform");

    let app = app::create_app();
    app.show().unwrap();
    log::info!("UI ready.");

    // 4. Allocate framebuffer (PSRAM-backed, 480×320×2 bytes RGB565)
    let fb_size = hardware::display::WIDTH * hardware::display::HEIGHT * 2;
    let mut framebuffer: alloc::boxed::Box<[u8]> = alloc::vec![0u8; fb_size].into_boxed_slice();
    log::info!("Framebuffer: {} bytes allocated.", fb_size);

    // 5. Main event loop
    loop {
        // Drive Slint timers & animations
        slint::platform::update_timers_and_animations();

        // Render if UI is dirty
        //
        // Safety: Rgb565Pixel is #[repr(transparent)] over u16.
        // Framebuffer is [u8; W*H*2], reinterpreting as &mut [Rgb565Pixel] of length W*H.
        sw.draw_if_needed(|renderer| {
            let pixels: &mut [Rgb565Pixel] = unsafe {
                core::slice::from_raw_parts_mut(
                    framebuffer.as_mut_ptr() as *mut Rgb565Pixel,
                    hardware::display::WIDTH * hardware::display::HEIGHT,
                )
            };
            renderer.render(pixels, hardware::display::WIDTH);
            // Push to ST7796 over SPI
            display.flush(&framebuffer);
        });

        // Poll touch & dispatch to Slint
        if let Some(event) = touch.poll() {
            dispatch_touch(&sw, event);
        }

        // Frame pacing — ~30fps balances responsiveness and CPU
        std::thread::sleep(Duration::from_millis(33));
    }
}
