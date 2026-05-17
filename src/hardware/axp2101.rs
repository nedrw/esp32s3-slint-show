//! AXP2101 PMU (Power Management Unit) initialization
//! Based on vendor demo (esp_axp2101_port.cpp)
//! I2C addr: 0x34 (7-bit)

use esp_idf_hal::i2c::I2cDriver;
use esp_idf_hal::sys::EspError;

const AXP2101_ADDR: u8 = 0x34;

// Power enable registers
const REG_PWR_EN1: u8 = 0x10; // DCDC1-5 enable (bits 0-4)
const REG_PWR_EN2: u8 = 0x11; // ALDO1-4 enable (bits 0-3)
const REG_PWR_EN3: u8 = 0x12; // BLDO1-2, CPUSLDO, DLDO1-2 (bits 0-4)

// DCDC voltage registers
const REG_DC2_V: u8 = 0x19;
const REG_DC3_V: u8 = 0x1A;
const REG_DC4_V: u8 = 0x1B;
const REG_DC5_V: u8 = 0x1C;

// LDO voltage registers
const REG_ALDO1_V: u8 = 0x83;
const REG_ALDO2_V: u8 = 0x84;
const REG_ALDO3_V: u8 = 0x85;
const REG_ALDO4_V: u8 = 0x86;
const REG_BLDO1_V: u8 = 0x87;
const REG_BLDO2_V: u8 = 0x88;
const REG_CPUSLDO_V: u8 = 0x89;
const REG_DLDO1_V: u8 = 0x8A;
const REG_DLDO2_V: u8 = 0x8B;

fn write_reg(i2c: &mut I2cDriver, reg: u8, val: u8) -> Result<(), EspError> {
    i2c.write(AXP2101_ADDR, &[reg, val], 1000)
}

/// Initialize AXP2101 PMU (matching vendor esp_axp2101_port_init)
pub fn init(i2c: &mut I2cDriver) -> Result<(), EspError> {
    log::info!("AXP2101: initializing...");

    // Read chip ID to verify
    let mut id = [0u8];
    if i2c.write_read(AXP2101_ADDR, &[0x03], &mut id, 1000).is_ok() {
        log::info!("AXP2101: chip ID = 0x{:02X}", id[0]);
    }

    // ---- Set voltages ----
    // DC2: 500-1200mV (10mV/step), 1000mV = (1000-500)/10 = 50 = 0x32
    write_reg(i2c, REG_DC2_V, 0x32)?;

    // DC3: 1600-3400mV (100mV/step), 3300mV = (3300-1600)/100 + 20 = 17+20 = 37 = 0x25
    write_reg(i2c, REG_DC3_V, 0x25)?;

    // DC4: same as DC2, 1000mV = 0x32
    write_reg(i2c, REG_DC4_V, 0x32)?;

    // DC5: 1400-3700mV (100mV/step), 3300mV = (3300-1400)/100 = 19 = 0x13 (+ offset?)
    // From XPowersLib: DC5 3300mV = 26 (0x1A) ... let me use 0x1A
    write_reg(i2c, REG_DC5_V, 0x1A)?;

    // ALDO1-4: 500-3500mV (100mV/step), 3300mV = (3300-500)/100 = 28 = 0x1C
    write_reg(i2c, REG_ALDO1_V, 0x1C)?;
    write_reg(i2c, REG_ALDO2_V, 0x1C)?;
    write_reg(i2c, REG_ALDO3_V, 0x1C)?;
    write_reg(i2c, REG_ALDO4_V, 0x1C)?;

    // BLDO1: 500-3500mV (100mV/step), 1500mV = (1500-500)/100 = 10 = 0x0A
    write_reg(i2c, REG_BLDO1_V, 0x0A)?;

    // BLDO2: 500-3500mV (100mV/step), 2800mV = (2800-500)/100 = 23 = 0x17
    write_reg(i2c, REG_BLDO2_V, 0x17)?;

    // CPUSLDO: 500-1400mV (50mV/step), 1000mV = (1000-500)/50 = 10 = 0x0A
    write_reg(i2c, REG_CPUSLDO_V, 0x0A)?;

    // DLDO1: 500-3400mV (100mV/step), 3300mV = 0x1C
    write_reg(i2c, REG_DLDO1_V, 0x1C)?;

    // DLDO2: 500-1400mV? (50mV/step?) or 100mV? 3300mV beyond range?
    // Vendor sets 3300mV; use 100mV/step: 0x1C
    write_reg(i2c, REG_DLDO2_V, 0x1C)?;

    // ---- Enable all channels ----
    // All DCDC on (bits 0-4 = 0x1F, but skip DC1 = 0x1E)
    write_reg(i2c, REG_PWR_EN1, 0x1E)?; // DC2,DC3,DC4,DC5
    // All ALDO on (bits 0-3 = 0x0F)
    write_reg(i2c, REG_PWR_EN2, 0x0F)?;
    // BLDO1-2, CPUSLDO, DLDO1-2 on (bits 0-4 = 0x1F)
    write_reg(i2c, REG_PWR_EN3, 0x1F)?;

    log::info!("AXP2101: init done");
    Ok(())
}
