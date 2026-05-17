use alloc::boxed::Box;
use core::time::Duration;

use esp_idf_hal::delay::FreeRtos;
use esp_idf_hal::i2c::{I2cConfig, I2cDriver};
use esp_idf_hal::units::FromValueType;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel};
use slint::platform::{Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalPosition, PhysicalSize};

use crate::hardware::{Display, Touch, TouchEvent, display, tca9554};

use crate::app;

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
        Duration::from_micros(unsafe { esp_idf_svc::sys::esp_timer_get_time() } as u64)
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
    let mut framebuffer: alloc::boxed::Box<[u8]> = alloc::vec![0u8; fb_size].into_boxed_slice();
    let mut last_touch_pos: Option<LogicalPosition> = None;

    loop {
        slint::platform::update_timers_and_animations();

        if let Some(event) = touch.poll() {
            dispatch_touch(&sw, event, &mut last_touch_pos);
        }

        sw.draw_if_needed(|renderer| {
            let pixels: &mut [Rgb565Pixel] = unsafe {
                core::slice::from_raw_parts_mut(
                    framebuffer.as_mut_ptr() as *mut Rgb565Pixel,
                    (w * h) as usize,
                )
            };
            renderer.render(pixels, w as usize);
            display.flush(&mut framebuffer);
        });

        FreeRtos::delay_ms(33);
    }
}
