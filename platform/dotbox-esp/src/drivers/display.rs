//! WS2812B 16×16 RGB 매트릭스 드라이버 (`dotbox_core::hal::Display` 구현).

use std::time::Duration;

use dotbox_core::hal::{Display, Rgb};
use dotbox_core::{Error, Result};
use esp_idf_hal::gpio::OutputPin;
use esp_idf_hal::peripheral::Peripheral;
use esp_idf_hal::rmt::config::TransmitConfig;
use esp_idf_hal::rmt::{PinState, Pulse, RmtChannel, TxRmtDriver, VariableLengthSignal};

use crate::board::PIN_LED_DATA;

/// 16×16 단일 패널 가로·세로 픽셀 수.
pub const PANEL_WIDTH: u16 = 16;
pub const PANEL_HEIGHT: u16 = 16;
pub const PANEL_PIXELS: usize = (PANEL_WIDTH as usize) * (PANEL_HEIGHT as usize);

/// 실기기 전원 보호용 기본·최대 밝기 비율(%).
pub const DEFAULT_BRIGHTNESS_PERCENT: u8 = 20;
pub const MAX_BRIGHTNESS_PERCENT: u8 = 25;

/// ESP32 RMT 기반 WS2812B 디스플레이 드라이버.
pub struct EspDisplay<'d> {
    tx: TxRmtDriver<'d>,
    t0: [Pulse; 2],
    t1: [Pulse; 2],
    pin: i32,
    brightness_percent: u8,
    /// 홀수 행을 반대로 배치하는 지그재그(serpentine) 배선 여부.
    serpentine: bool,
    /// 사전 할당 GRB 버퍼 (256 × 3바이트).
    grb_buf: [u8; PANEL_PIXELS * 3],
}

impl<'d> EspDisplay<'d> {
    /// RMT 채널과 데이터 핀(`PIN_LED_DATA`)으로 WS2812B 디스플레이 드라이버를 초기화한다.
    pub fn new<C: RmtChannel>(
        channel: impl Peripheral<P = C> + 'd,
        pin: impl Peripheral<P = impl OutputPin> + 'd,
    ) -> Result<Self> {
        let config = TransmitConfig::new().clock_divider(1);
        let tx = TxRmtDriver::new(channel, pin, &config).map_err(|_| Error::Io)?;
        let ticks_hz = tx.counter_clock().map_err(|_| Error::Io)?;

        // WS2812B 표준 타이밍: 0비트(H 350ns / L 800ns), 1비트(H 700ns / L 600ns)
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
            pin: PIN_LED_DATA,
            brightness_percent: DEFAULT_BRIGHTNESS_PERCENT,
            serpentine: false,
            grb_buf: [0; PANEL_PIXELS * 3],
        })
    }

    /// 지그재그(serpentine) 배선 매트릭스 여부를 설정한다.
    pub fn set_serpentine(&mut self, serpentine: bool) {
        self.serpentine = serpentine;
    }

    /// 현재 설정된 데이터 핀 번호를 돌려준다.
    pub fn pin(&self) -> i32 {
        self.pin
    }

    /// 현재 밝기 비율(%)을 돌려준다.
    pub fn brightness_percent(&self) -> u8 {
        self.brightness_percent
    }

    /// 사전 할당된 GRB 버퍼 참조를 돌려준다.
    pub fn grb_buf(&self) -> &[u8; PANEL_PIXELS * 3] {
        &self.grb_buf
    }

    /// 논리 좌표(행 우선 인덱스)를 실제 LED 체인 인덱스로 변환한다.
    fn physical_index(&self, logical_idx: usize) -> usize {
        if !self.serpentine {
            return logical_idx;
        }
        let width = PANEL_WIDTH as usize;
        let y = logical_idx / width;
        let x = logical_idx % width;
        if y % 2 == 1 {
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
            // WS2812B 전송 순서: G -> R -> B
            self.grb_buf[base] = ((u16::from(px.g) * scale) / 100) as u8;
            self.grb_buf[base + 1] = ((u16::from(px.r) * scale) / 100) as u8;
            self.grb_buf[base + 2] = ((u16::from(px.b) * scale) / 100) as u8;
        }

        // 8KB 메인 태스크 스택 오버플로를 막기 위해 힙 버퍼(VariableLengthSignal)에 펄스를 담아 일괄 전송한다.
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
        // 0은 화면 끄기, 그 외에는 전원 보호를 위해 최대 25%로 제한
        self.brightness_percent = percent.min(MAX_BRIGHTNESS_PERCENT);
        Ok(())
    }
}