//! FT6336 capacitive touch controller via I2C
//!
//! Default I2C address: 0x38 (7-bit)
//! Pin mapping: SDA=4  SCL=5

use esp_idf_hal::i2c::{I2cConfig, I2cDriver};
use esp_idf_hal::peripheral::Peripheral;

/// FT6336 I2C address (7-bit)
const FT6336_ADDR: u8 = 0x38;

/// Registers
const REG_TD_STATUS: u8 = 0x02;
const REG_P1_XH: u8 = 0x03;
const REG_P1_XL: u8 = 0x04;
const REG_P1_YH: u8 = 0x05;
const REG_P1_YL: u8 = 0x06;

/// Touch event type
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchEvent {
    Down { x: u16, y: u16 },
    Move { x: u16, y: u16 },
    Up,
}

/// FT6336 touch driver
pub struct Touch<'d> {
    i2c: I2cDriver<'d>,
    last_x: u16,
    last_y: u16,
    last_touched: bool,
}

impl<'d> Touch<'d> {
    /// Initialize I2C and the touch controller.
    pub fn new(
        i2c: impl Peripheral<P = impl esp_idf_hal::i2c::I2c2> + 'd,
        sda: impl Peripheral<P = impl esp_idf_hal::gpio::Output> + 'd,
        scl: impl Peripheral<P = impl esp_idf_hal::gpio::Output> + 'd,
    ) -> Result<Self, esp_idf_sys::EspError> {
        let config = I2cConfig::new().baudrate(400.kHz().into());
        let i2c = I2cDriver::new(i2c, sda, scl, &config)?;

        Ok(Self {
            i2c,
            last_x: 0,
            last_y: 0,
            last_touched: false,
        })
    }

    /// Poll the touch controller.
    ///
    /// Returns `Some(TouchEvent)` on state change, `None` otherwise.
    pub fn poll(&mut self) -> Option<TouchEvent> {
        let mut buf = [0u8; 5];
        if self.read_regs(REG_TD_STATUS, &mut buf).is_err() {
            return None;
        }

        let num_touches = buf[0] & 0x0F;
        let touched = num_touches > 0;

        if touched {
            // FT6336: 12-bit X/Y
            let x = (((buf[1] & 0x0F) as u16) << 8) | buf[2] as u16;
            let y = (((buf[3] & 0x0F) as u16) << 8) | buf[4] as u16;

            let mapped = self.map_coordinates(x, y);

            let event = if !self.last_touched {
                TouchEvent::Down {
                    x: mapped.0,
                    y: mapped.1,
                }
            } else if mapped.0 != self.last_x || mapped.1 != self.last_y {
                TouchEvent::Move {
                    x: mapped.0,
                    y: mapped.1,
                }
            } else {
                self.last_x = mapped.0;
                self.last_y = mapped.1;
                return None;
            };

            self.last_x = mapped.0;
            self.last_y = mapped.1;
            self.last_touched = true;
            Some(event)
        } else if self.last_touched {
            self.last_touched = false;
            Some(TouchEvent::Up)
        } else {
            None
        }
    }

    /// Map raw FT6336 coordinates to display coordinates (480×320).
    ///
    /// Adjust swap/invert here based on your panel orientation.
    fn map_coordinates(&self, raw_x: u16, raw_y: u16) -> (u16, u16) {
        let x = raw_x.clamp(0, 479);
        let y = raw_y.clamp(0, 319);
        // Invert: (479 - x, 319 - y)
        // Swap:   (y, x)
        (x, y)
    }

    /// Read consecutive registers from FT6336 via I2C.
    fn read_regs(&mut self, reg: u8, buf: &mut [u8]) -> Result<(), esp_idf_sys::EspError> {
        self.i2c.write_read(FT6336_ADDR, &[reg], buf)?;
        Ok(())
    }
}
