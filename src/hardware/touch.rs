//! FT6336 capacitive touch controller via I2C
//!
//! I2C address: 0x38 (7-bit)
//! Pins: SDA=8 SCL=7 (I2C0)

use esp_idf_hal::i2c::I2cDriver;
use esp_idf_hal::sys::EspError;

const FT6336_ADDR: u8 = 0x38;
const REG_TD_STATUS: u8 = 0x02;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchEvent {
    Down { x: u16, y: u16 },
    Move { x: u16, y: u16 },
    Up,
}

pub struct Touch<'d> {
    i2c: I2cDriver<'d>,
    last_x: u16,
    last_y: u16,
    last_touched: bool,
}

impl<'d> Touch<'d> {
    pub fn new(i2c: I2cDriver<'d>) -> Self {
        Self {
            i2c,
            last_x: 0,
            last_y: 0,
            last_touched: false,
        }
    }

    pub fn poll(&mut self) -> Option<TouchEvent> {
        let mut buf = [0u8; 5];
        if self.read_regs(REG_TD_STATUS, &mut buf).is_err() {
            return None;
        }

        let num_touches = buf[0] & 0x0F;
        let touched = num_touches > 0;

        if touched {
            let raw_x = (((buf[1] & 0x0F) as u16) << 8) | buf[2] as u16;
            let raw_y = (((buf[3] & 0x0F) as u16) << 8) | buf[4] as u16;
            let mapped = self.map_coordinates(raw_x, raw_y);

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

    fn map_coordinates(&self, raw_x: u16, raw_y: u16) -> (u16, u16) {
        // FT6336 coordinate system is opposite to display (both X and Y inverted)
        // Display: 320x480, MADCTL=0x88 (MY=1 vertical flip)
        // Touch: raw_x range ~0-320, raw_y range ~0-480, both inverted
        let x = 319u16.saturating_sub(raw_x);
        let y = 479u16.saturating_sub(raw_y);
        (x, y)
    }

    fn read_regs(&mut self, reg: u8, buf: &mut [u8]) -> Result<(), EspError> {
        self.i2c.write_read(FT6336_ADDR, &[reg], buf, 1000u32)?;
        Ok(())
    }
}
