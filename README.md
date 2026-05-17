# ESP32-S3 Slint Show

基于 Slint 的 ESP32-S3 界面演示项目，适配 ST7796 320×480 SPI 显示屏和 FT6336 I2C 触摸。

## 硬件

- **MCU**: ESP32-S3（Xtensa LX7 @ 240 MHz，8 MB PSRAM）
- **屏幕**: ST7796 320×480，SPI @ 80 MHz
- **触摸**: FT6336，I2C @ 400 kHz
- **PMU**: AXP2101（由 bootloader 预初始化，无需代码配置）

## 构建

```bash
# 需要 Rust nightly + Xtensa 目标（通过 espup 安装）
cargo build --release
```

## 性能要点

- Slint 软件渲染器 + `ReusedBuffer`，仅重绘脏区域
- SPI 局部刷新：每帧只传输变化的屏幕区域（约 2-30 KB，而非全帧 307 KB）
- 帧率控制：目标 30 fps，按渲染耗时补足剩余时间片，而非固定延迟叠加
- 每 ~5 秒通过串口输出 FPS 日志

## 引脚映射

| 信号 | GPIO |
|------|------|
| SPI MOSI | 1 |
| SPI CLK  | 5 |
| SPI DC   | 3 |
| backlight BL   | 6 |
| I2C SDA  | 8 |
| I2C SCL  | 7 |
