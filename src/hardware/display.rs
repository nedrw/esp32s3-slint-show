//! ST7796 320x480 SPI display driver
//! Based on vendor demo (esp_3inch5_lcd_port.cpp)
//!
//! Pins: MOSI=1 CLK=5 DC=3 CS=NC RST=NC(via TCA9554) BL=6

use esp_idf_hal::delay::FreeRtos;
use esp_idf_hal::gpio::{Output, OutputPin, PinDriver};
use esp_idf_hal::spi::{
    SPI2, SpiDeviceDriver, SpiDriver,
    config::{Config as SpiConfig, DriverConfig, MODE_0},
};
use esp_idf_hal::sys::EspError;
use esp_idf_hal::units::FromValueType;

const CASET: u8 = 0x2A;
const PASET: u8 = 0x2B;
const RAMWR: u8 = 0x2C;

pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 480;

pub struct Display<'d> {
    spi: SpiDeviceDriver<'d, SpiDriver<'d>>,
    dc: PinDriver<'d, Output>,
    _bl: PinDriver<'d, Output>,
}

impl<'d> Display<'d> {
    pub fn new(
        spi_periph: SPI2<'d>,
        sclk: impl OutputPin + 'd,
        mosi: impl OutputPin + 'd,
        dc_pin: impl OutputPin + 'd,
        bl_pin: impl OutputPin + 'd,
    ) -> Result<Self, EspError> {
        let spi_driver = SpiDriver::new(
            spi_periph,
            sclk,
            mosi,
            None::<esp_idf_hal::gpio::Gpio0<'d>>,
            &DriverConfig::new(),
        )?;

        let spi_config = SpiConfig::new()
            .baudrate(80_000_000_u32.Hz().into())
            .data_mode(MODE_0);

        let spi = SpiDeviceDriver::new(
            spi_driver,
            None::<esp_idf_hal::gpio::Gpio0<'d>>,
            &spi_config,
        )?;

        let dc = PinDriver::output(dc_pin)?;
        let mut _bl = PinDriver::output(bl_pin)?;
        _bl.set_high()?;

        let mut display = Self { spi, dc, _bl };
        display.init_sequence();
        Ok(display)
    }

    fn init_sequence(&mut self) {
        // MADCTL value:
        // 0x00 = default (no flip, RGB order)
        // 0x08 = BGR=1 (BGR color filter panel)
        // 0x40 = MX=1 (horizontal mirror)
        // 0x48 = MX=1 + BGR=1
        // 0x80 = MY=1 (vertical flip)
        // 0xC0 = MX=1 + MY=1 (180 rotation)
        self.send_madctl(0x88); // MY + BGR (vertical flip)

        let seq: &[(u8, &[u8], u32)] = &[
            (0x11, &[], 120),
            (0x3A, &[0x55], 0),
            (0xF0, &[0xC3], 0),
            (0xF0, &[0x96], 0),
            (0xB4, &[0x01], 0),
            (0xB7, &[0xC6], 0),
            (0xC0, &[0x80, 0x45], 0),
            (0xC1, &[0x13], 0),
            (0xC2, &[0xA7], 0),
            (0xC5, &[0x0A], 0),
            (0xE8, &[0x40, 0x8A, 0x00, 0x00, 0x29, 0x19, 0xA5, 0x33], 0),
            (
                0xE0,
                &[
                    0xD0, 0x08, 0x0F, 0x06, 0x06, 0x33, 0x30, 0x33, 0x47, 0x17, 0x13, 0x13, 0x2B,
                    0x31,
                ],
                0,
            ),
            (
                0xE1,
                &[
                    0xD0, 0x0A, 0x11, 0x0B, 0x09, 0x07, 0x2F, 0x33, 0x47, 0x38, 0x15, 0x16, 0x2C,
                    0x32,
                ],
                0,
            ),
            (0xF0, &[0x3C], 0),
            (0xF0, &[0x69], 120),
            (0x21, &[], 0),
            (0x29, &[], 0),
        ];

        for &(cmd, data, delay_ms) in seq {
            self.send(cmd, data);
            if delay_ms > 0 {
                FreeRtos::delay_ms(delay_ms);
            }
        }
    }

    /// Send MADCTL with logging
    fn send_madctl(&mut self, val: u8) {
        log::info!(
            "MADCTL=0x{:02X} (MX={} MY={} BGR={})",
            val,
            if val & 0x40 != 0 { "Y" } else { "N" },
            if val & 0x80 != 0 { "Y" } else { "N" },
            if val & 0x08 != 0 { "Y" } else { "N" },
        );
        self.send(0x36, &[val]);
    }

    fn send(&mut self, cmd: u8, data: &[u8]) {
        self.dc.set_low().ok();
        self.spi.write(&[cmd]).ok();
        if !data.is_empty() {
            self.dc.set_high().ok();
            self.spi.write(data).ok();
        }
    }

    pub fn set_window(&mut self, x: u16, y: u16, w: u16, h: u16) {
        let x2 = x + w - 1;
        let y2 = y + h - 1;
        self.send(CASET, &[(x >> 8) as u8, x as u8, (x2 >> 8) as u8, x2 as u8]);
        self.send(PASET, &[(y >> 8) as u8, y as u8, (y2 >> 8) as u8, y2 as u8]);
    }

    /// Full-screen flush (fallback when dirty region is large or unknown).
    /// Swaps the entire framebuffer LE→BE for SPI, then restores for Slint's reuse.
    pub fn flush(&mut self, framebuffer: &mut [u8]) {
        // When most of the screen is dirty, a full flush is simpler and avoids
        // the per-row SPI overhead of flush_region.
        self.set_window(0, 0, WIDTH as u16, HEIGHT as u16);
        self.dc.set_low().ok();
        self.spi.write(&[RAMWR]).ok();
        self.dc.set_high().ok();
        // Slint Rgb565Pixel is little-endian, ST7796 expects big-endian.
        // Swap for SPI, then restore so Slint's ReusedBuffer reads clean background.
        for chunk in framebuffer.chunks_exact_mut(2) {
            chunk.swap(0, 1);
        }
        self.spi.write(framebuffer).ok();
        for chunk in framebuffer.chunks_exact_mut(2) {
            chunk.swap(0, 1);
        }
    }

    /// Partial flush: only write the dirty [x..x+w, y..y+h] region over SPI.
    ///
    /// The ST7796 GRAM auto-increments within the set window, so we can send
    /// all rows of the region in one continuous write. But since framebuffer
    /// rows are not contiguous in memory (row-major layout), we swap and send
    /// one row at a time to avoid a temporary allocation.
    ///
    /// Bytes in the dirty region are swapped LE→BE for SPI, then restored.
    pub fn flush_region(&mut self, framebuffer: &mut [u8], x: u16, y: u16, w: u16, h: u16) {
        if w == 0 || h == 0 {
            return;
        }
        let fb_w = WIDTH as u16;

        self.set_window(x, y, w, h);
        self.dc.set_low().ok();
        self.spi.write(&[RAMWR]).ok();
        self.dc.set_high().ok();

        // Send each row: swap → SPI write → swap back
        let row_bytes = w as usize * 2;
        for row in y..y + h {
            let start = (row as usize * fb_w as usize + x as usize) * 2;
            let end = start + row_bytes;
            let line = &mut framebuffer[start..end];

            // LE → BE
            for chunk in line.chunks_exact_mut(2) {
                chunk.swap(0, 1);
            }
            self.spi.write(line).ok();
            // Restore LE for Slint's ReusedBuffer
            for chunk in line.chunks_exact_mut(2) {
                chunk.swap(0, 1);
            }
        }
    }
}
