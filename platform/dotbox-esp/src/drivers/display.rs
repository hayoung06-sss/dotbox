use std::time::Duration;

use dotbox_core::hal::{Display, Rgb};
use dotbox_core::{Error, Result};
use esp_idf_hal::gpio::OutputPin;
use esp_idf_hal::peripheral::Peripheral;
use esp_idf_hal::rmt::config::TransmitConfig;
use esp_idf_hal::rmt::{PinState, Pulse, RmtChannel, TxRmtDriver, VariableLengthSignal};

pub const PANEL_WIDTH: u16 = 16;
pub const PANEL_HEIGHT: u16 = 16;
pub const PANEL_PIXELS: usize = (PANEL_WIDTH as usize) * (PANEL_HEIGHT as usize);

pub const DEFAULT_BRIGHTNESS_PERCENT: u8 = 20;
pub const MAX_BRIGHTNESS_PERCENT: u8 = 25;

pub struct EspDisplay<'d> {
    tx: TxRmtDriver<'d>,
    t0: [Pulse; 2],
    t1: [Pulse; 2],
    pin: i32,
    brightness_percent: u8,
    serpentine: bool,
    grb_buf: [u8; PANEL_PIXELS * 3],
}

impl<'d> EspDisplay<'d> {
    pub fn new<C: RmtChannel>(
        channel: impl Peripheral<P = C> + 'd,
        pin: impl Peripheral<P = impl OutputPin> + 'd,
        pin_num: i32,
    ) -> Result<Self> {
        let config = TransmitConfig::new().clock_divider(1);
        let tx = TxRmtDriver::new(channel, pin, &config).map_err(|_| Error::Io)?;
        let ticks_hz = tx.counter_clock().map_err(|_| Error::Io)?;

        let t0h = Pulse::new_with_duration(ticks_hz, PinState::High, &Duration::from_nanos(350))
            .map_err(|_| Error::Io)?;
        let t0l = Pulse::new_with_duration(ticks_hz, PinState::Low, &Duration::from_nanos(800))
            .map_err(|_| Error::Io)?;
        let t1h = Pulse::new_with_duration(ticks_hz, PinState::High, &Duration::from_nanos(700))
            .map_err(|_| Error::Io)?;
        let t1l = Pulse::new_with_duration(ticks_hz, PinState::Low, &Duration::from_nanos(600))
            .map_err(|_| Error::Io)?;

        Ok(Self {
            tx,
            t0: [t0h, t0l],
            t1: [t1h, t1l],
            pin: pin_num,
            brightness_percent: DEFAULT_BRIGHTNESS_PERCENT,
            serpentine: false,
            grb_buf: [0; PANEL_PIXELS * 3],
        })
    }

    pub fn set_serpentine(&mut self, serpentine: bool) {
        self.serpentine = serpentine;
    }

    pub fn pin(&self) -> i32 {
        self.pin
    }

    pub fn brightness_percent(&self) -> u8 {
        self.brightness_percent
    }

    pub fn grb_buf(&self) -> &[u8; PANEL_PIXELS * 3] {
        &self.grb_buf
    }

    fn physical_index(&self, logical_idx: usize) -> usize {
        if !self.serpentine {
            return logical_idx;
        }
        let width = PANEL_WIDTH as usize;
        let y = logical_idx / width;
        let x = logical_idx % width;
        if y % 2 == 0 {
            y * width + (width - 1 - x)
        } else {
            logical_idx
        }
    }
}

impl Display for EspDisplay<'_> {
    fn width(&self) -> u16 {
        PANEL_WIDTH
    }

    fn height(&self) -> u16 {
        PANEL_HEIGHT
    }

    fn write_frame(&mut self, pixels: &[Rgb]) -> Result<()> {
        let scale = u16::from(self.brightness_percent);
        for (logical_idx, px) in pixels.iter().take(PANEL_PIXELS).enumerate() {
            let base = self.physical_index(logical_idx) * 3;
            self.grb_buf[base] = ((u16::from(px.g) * scale) / 100) as u8;
            self.grb_buf[base + 1] = ((u16::from(px.r) * scale) / 100) as u8;
            self.grb_buf[base + 2] = ((u16::from(px.b) * scale) / 100) as u8;
        }

        let mut signal = VariableLengthSignal::with_capacity(PANEL_PIXELS * 24);
        for &byte in &self.grb_buf {
            for bit in (0..8).rev() {
                let pulse = if (byte >> bit) & 1 != 0 {
                    &self.t1
                } else {
                    &self.t0
                };
                signal.push(pulse).map_err(|_| Error::Io)?;
            }
        }
        self.tx.start_blocking(&signal).map_err(|_| Error::Io)?;
        Ok(())
    }

    fn set_brightness_percent(&mut self, percent: u8) -> Result<()> {
        self.brightness_percent = percent.min(MAX_BRIGHTNESS_PERCENT);
        Ok(())
    }
}