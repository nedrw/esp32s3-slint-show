//! TCA9554 I2C IO Expander - controls display RST
//! Based on vendor demo (main.cpp io_expander_init)

use esp_idf_hal::delay::FreeRtos;
use esp_idf_hal::i2c::I2cDriver;
use esp_idf_hal::sys::EspError;

const TCA9554_ADDR: u8 = 0x20;

const REG_CONFIG: u8 = 0x03;
const REG_OUTPUT: u8 = 0x01;

/// Reset the display via TCA9554 Pin 1 (matching vendor io_expander_init)
pub fn reset_display(i2c: &mut I2cDriver) -> Result<(), EspError> {
    // Set all pins as outputs
    i2c.write(TCA9554_ADDR, &[REG_CONFIG, 0x00], 1000)?;

    // Set all outputs low (RST = 0)
    i2c.write(TCA9554_ADDR, &[REG_OUTPUT, 0x00], 1000)?;
    FreeRtos::delay_ms(100);

    // Set pin 1 high (RST = 1)
    i2c.write(TCA9554_ADDR, &[REG_OUTPUT, 0x02], 1000)?;
    FreeRtos::delay_ms(100);

    log::info!("TCA9554: display reset done");
    Ok(())
}
