//! ST7796 480×320 SPI display driver
//!
//! Pin mapping (from sdkconfig.defaults):
//!   MOSI=11  CLK=12  CS=10  DC=13  RST=9  BL=6

use core::ptr;
use esp_idf_hal::delay::FreeRtos;
use esp_idf_hal::gpio::{Output, PinDriver};
use esp_idf_hal::peripheral::Peripheral;
use esp_idf_hal::spi::{config::Config as SpiConfig, SpiDeviceDriver, SpiDriver, SpiDriverConfig};

// ST7796 command constants
const SWRESET: u8 = 0x01;
const SLPOUT: u8  = 0x11;
const NORON: u8   = 0x13;
const INVON: u8   = 0x21;
const DISPON: u8  = 0x29;
const CASET: u8   = 0x2A;
const PASET: u8   = 0x2B;
const RAMWR: u8   = 0x2C;
const MADCTL: u8  = 0x36;
const COLMOD: u8  = 0x3A;

/// Display dimensions
pub const WIDTH: usize  = 480;
pub const HEIGHT: usize = 320;

/// ST7796 display driver
pub struct Display<'d> {
    spi: SpiDeviceDriver<'d, SpiDriver<'d>>,
    dc: PinDriver<'d, impl Output, Output>,
    _cs: PinDriver<'d, impl Output, Output>,
    _rst: PinDriver<'d, impl Output, Output>,
    _bl: PinDriver<'d, impl Output, Output>,
}

impl<'d> Display<'d> {
    /// Initialize the SPI bus + ST7796 hardware.
    pub fn new(
        spi: impl Peripheral<P = impl esp_idf_hal::spi::Spi2> + 'd,
        sclk: impl Peripheral<P = impl Output> + 'd,
        mosi: impl Peripheral<P = impl Output> + 'd,
        cs: impl Peripheral<P = impl Output> + 'd,
        dc: impl Peripheral<P = impl Output> + 'd,
        rst: impl Peripheral<P = impl Output> + 'd,
        bl: impl Peripheral<P = impl Output> + 'd,
    ) -> Result<Self, esp_idf_sys::EspError> {
        let spi_driver = SpiDriver::new(
            spi,
            sclk,
            mosi,
            None::<impl Peripheral<P = impl Output>>,
            &SpiDriverConfig::new(),
        )?;

        let spi_config = SpiConfig::new()
            .baudrate(40.MHz().into())
            .data_mode(esp_idf_hal::spi::SpiMode::_0);

        let spi = SpiDeviceDriver::new(spi_driver, Some(cs), &spi_config)?;

        let dc = PinDriver::output(dc)?;
        let _cs = PinDriver::output(cs)?;
        let _rst = PinDriver::output(rst)?;
        let mut _bl = PinDriver::output(bl)?;

        let mut display = Self { spi, dc, _cs, _rst, _bl };

        display.hard_reset();
        display.init_sequence();

        _bl.set_high()?;
        Ok(display)
    }

    /// Hardware reset via RST pin
    fn hard_reset(&mut self) {
        self._rst.set_low().ok();
        FreeRtos::delay_ms(10);
        self._rst.set_high().ok();
        FreeRtos::delay_ms(120);
    }

    /// Send ST7796 initialization command sequence
    fn init_sequence(&mut self) {
        self.command(SWRESET, &[]);
        FreeRtos::delay_ms(150);

        self.command(SLPOUT, &[]);
        FreeRtos::delay_ms(120);

        // 16-bit RGB565 pixel format
        self.command(COLMOD, &[0x55]);
        FreeRtos::delay_ms(10);

        // Memory access control
        // 0x48 = MX + BGR for landscape 480×320 (adjust if image is flipped)
        self.command(MADCTL, &[0x48]);

        // Display inversion (use INVOFF=0x20 if colors are inverted)
        self.command(INVON, &[]);

        self.command(NORON, &[]);
        FreeRtos::delay_ms(10);

        self.command(DISPON, &[]);
        FreeRtos::delay_ms(20);
    }

    /// Send a command byte followed by data bytes.
    /// DC=low for command, DC=high for data.
    fn command(&mut self, cmd: u8, data: &[u8]) {
        self.dc.set_low().ok();
        self.spi_write(&[cmd]);
        if !data.is_empty() {
            self.dc.set_high().ok();
            self.spi_write(data);
        }
    }

    /// Set the pixel write window (column + page address).
    pub fn set_window(&mut self, x: u16, y: u16, w: u16, h: u16) {
        let x1 = x;
        let x2 = x + w - 1;
        let y1 = y;
        let y2 = y + h - 1;

        self.command(CASET, &[
            (x1 >> 8) as u8, (x1 & 0xFF) as u8,
            (x2 >> 8) as u8, (x2 & 0xFF) as u8,
        ]);
        self.command(PASET, &[
            (y1 >> 8) as u8, (y1 & 0xFF) as u8,
            (y2 >> 8) as u8, (y2 & 0xFF) as u8,
        ]);
    }

    /// Full-frame update: set window → RAMWR → pixel data
    pub fn flush(&mut self, framebuffer: &[u8]) {
        self.set_window(0, 0, WIDTH as u16, HEIGHT as u16);
        self.command(RAMWR, &[]);
        // DC already high from command(); write pixels
        self.dc.set_high().ok();
        self.spi_write(framebuffer);
    }

    /// Low-level SPI write (DC must already be set)
    fn spi_write(&mut self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        let mut t = esp_idf_sys::spi_transaction_t {
            length: (data.len() * 8) as u32,
            tx_buffer: data.as_ptr() as *const core::ffi::c_void,
            rx_buffer: ptr::null_mut(),
            ..Default::default()
        };
        unsafe {
            let _ = esp_idf_sys::spi_device_acquire_bus(
                self.spi.handle() as *mut _,
                core::time::Duration::from_millis(100),
            );
            esp_idf_sys::spi_device_transmit(self.spi.handle() as *mut _, &mut t);
            esp_idf_sys::spi_device_release_bus(self.spi.handle() as *mut _);
        }
    }
}
