use alloc::boxed::Box;
use core::time::Duration;

use esp_idf_hal::delay::FreeRtos;
use esp_idf_hal::i2c::{I2cConfig, I2cDriver};
use esp_idf_hal::units::FromValueType;
use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PhysicalRegion, RepaintBufferType, Rgb565Pixel,
};
use slint::platform::{Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalPosition, PhysicalSize};

use crate::hardware::{Display, Touch, TouchEvent, display, tca9554};

use crate::app;

// ── Helper: elapsed microseconds since boot ──
fn now_us() -> u64 {
    (unsafe { esp_idf_svc::sys::esp_timer_get_time() }) as u64
}

struct EspPlatform {
    window: alloc::rc::Rc<MinimalSoftwareWindow>,
}

impl EspPlatform {
    fn new() -> Self {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
        Self { window }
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
        Duration::from_micros(now_us())
    }
}

fn dispatch_touch(
    sw: &MinimalSoftwareWindow,
    event: TouchEvent,
    last_pos: &mut Option<LogicalPosition>,
) {
    match event {
        TouchEvent::Down { x, y } => {
            let pos = PhysicalPosition::new(x as i32, y as i32).to_logical(1.0);
            *last_pos = Some(pos);
            sw.dispatch_event(WindowEvent::PointerPressed {
                position: pos,
                button: PointerEventButton::Left,
            });
        }
        TouchEvent::Move { x, y } => {
            let pos = PhysicalPosition::new(x as i32, y as i32).to_logical(1.0);
            *last_pos = Some(pos);
            sw.dispatch_event(WindowEvent::PointerMoved { position: pos });
        }
        TouchEvent::Up => {
            let pos = last_pos.unwrap_or(LogicalPosition::new(0.0, 0.0));
            sw.dispatch_event(WindowEvent::PointerReleased {
                position: pos,
                button: PointerEventButton::Left,
            });
            *last_pos = None;
        }
    }
}

pub fn run() {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    log::info!("ESP32-S3 Slint Show");

    let peripherals = esp_idf_hal::peripherals::Peripherals::take().unwrap();
    let pins = peripherals.pins;

    let i2c_config = I2cConfig::new().baudrate(400_000_u32.Hz().into());
    let mut i2c =
        I2cDriver::new(peripherals.i2c0, pins.gpio8, pins.gpio7, &i2c_config).expect("I2C");

    tca9554::reset_display(&mut i2c).expect("TCA9554");

    let mut display = Display::new(
        peripherals.spi2,
        pins.gpio5,
        pins.gpio1,
        pins.gpio3,
        pins.gpio6,
    )
    .expect("Display");

    let mut touch = Touch::new(i2c);

    let w = display::WIDTH as u32;
    let h = display::HEIGHT as u32;

    let platform = EspPlatform::new();
    let sw = platform.window();
    sw.set_size(PhysicalSize::new(w, h));
    slint::platform::set_platform(Box::new(platform)).expect("Slint");

    let app = app::create_app();
    // Force window size after show
    app.window().set_size(PhysicalSize::new(w, h));
    app.show().unwrap();
    log::info!("UI {}x{}", w, h);

    let fb_size = (w * h * 2) as usize;
    let total_pixels = (w * h) as usize;
    let mut framebuffer: alloc::boxed::Box<[u8]> = alloc::vec![0u8; fb_size].into_boxed_slice();
    let mut last_touch_pos: Option<LogicalPosition> = None;

    // ── Frame pacing ──
    const TARGET_FRAME_US: u64 = 33_000; // ~30 fps
    // Threshold: if dirty area > 75% of screen, do full flush (fewer SPI commands)
    const FULL_FLUSH_THRESHOLD: u32 = 75;
    let full_pixels = total_pixels as u32;

    // FPS counter
    let mut frame_count: u64 = 0;
    let mut last_fps_log_us: u64 = now_us();
    // Track dirty region size for perf logging (written inside draw_if_needed closure).
    // Holds the previous frame's value when draw_if_needed skips (no redraw needed).
    let mut last_dirty_pixels: u32 = 0;

    loop {
        let frame_start_us = now_us();

        // ── Update Slint animations & timers ──
        slint::platform::update_timers_and_animations();

        // ── Poll touch ──
        if let Some(event) = touch.poll() {
            dispatch_touch(&sw, event, &mut last_touch_pos);
        }

        // ── Render + partial SPI flush ──
        // (last_dirty_pixels is updated inside the closure if redraw happens;
        //  otherwise retains the previous value for logging)
        sw.draw_if_needed(|renderer| {
            // Cast framebuffer bytes to Rgb565Pixel slice for Slint
            let pixels: &mut [Rgb565Pixel] = unsafe {
                core::slice::from_raw_parts_mut(
                    framebuffer.as_mut_ptr() as *mut Rgb565Pixel,
                    total_pixels,
                )
            };

            // render() writes only dirty pixels into the buffer and returns
            // the PhysicalRegion that was actually touched this frame.
            let dirty_region: PhysicalRegion = renderer.render(pixels, w as usize);

            // Extract bounding box of the dirty area.
            // On the first frame (or full repaint) this covers the whole screen;
            // on subsequent frames it's typically a small widget or animated area.
            let dirty_origin = dirty_region.bounding_box_origin();
            let dirty_size = dirty_region.bounding_box_size();
            let dx = dirty_origin.x.max(0) as u16;
            let dy = dirty_origin.y.max(0) as u16;
            let dw = dirty_size.width.max(0) as u16;
            let dh = dirty_size.height.max(0) as u16;

            if dw > 0 && dh > 0 {
                let dirty_pixels = dw as u32 * dh as u32;
                last_dirty_pixels = dirty_pixels;
                // Use partial flush for small-to-medium dirty areas, full flush for
                // large ones (avoids per-row SPI overhead when most of screen is dirty).
                if dirty_pixels * 100 < full_pixels * FULL_FLUSH_THRESHOLD {
                    display.flush_region(&mut framebuffer, dx, dy, dw, dh);
                } else {
                    display.flush(&mut framebuffer);
                }
            }
        });

        // ── Frame pacing: sleep only for the remaining time budget ──
        let elapsed_us = now_us() - frame_start_us;
        if elapsed_us < TARGET_FRAME_US {
            FreeRtos::delay_ms(((TARGET_FRAME_US - elapsed_us) / 1000) as u32);
        }

        // ── Periodic FPS logging (every ~5s) ──
        frame_count += 1;
        let now = now_us();
        if now - last_fps_log_us > 5_000_000 {
            let dt_s = (now - last_fps_log_us) as f64 / 1_000_000.0;
            let fps = frame_count as f64 / dt_s;
            let frame_ms = elapsed_us as f64 / 1000.0;
            log::info!(
                "FPS: {:.0} | frame: {:.0}ms | dirty: {} px ({:.0}%)",
                fps,
                frame_ms,
                last_dirty_pixels,
                last_dirty_pixels as f64 / full_pixels as f64 * 100.0,
            );
            frame_count = 0;
            last_fps_log_us = now;
        }
    }
}
