//! WS2812B 16×16 RGB 매트릭스 드라이버 (`dotbox_core::hal::Display` 구현).

use crate::board::PIN_LED_DATA;
use dotbox_core::Result;
use dotbox_core::hal::{Display, Rgb};

/// 16×16 단일 패널 가로·세로 픽셀 수.
pub const PANEL_WIDTH: u16 = 16;
pub const PANEL_HEIGHT: u16 = 16;
pub const PANEL_PIXELS: usize = (PANEL_WIDTH as usize) * (PANEL_HEIGHT as usize);

/// 실기기 전원 보호용 기본·최대 밝기 비율(%).
pub const DEFAULT_BRIGHTNESS_PERCENT: u8 = 20;
pub const MAX_BRIGHTNESS_PERCENT: u8 = 25;

/// ESP32 RMT 기반 WS2812B 디스플레이 드라이버.
pub struct EspDisplay {
    pin: i32,
    brightness_percent: u8,
    /// 렌더 경로 힙 할당 방지를 위한 사전 할당 GRB 전송 버퍼 (256 × 3바이트).
    grb_buf: [u8; PANEL_PIXELS * 3],
}

impl EspDisplay {
    /// 보드 핀맵(`PIN_LED_DATA`)으로 디스플레이 드라이버를 초기화한다.
    pub fn new() -> Result<Self> {
        Ok(Self {
            pin: PIN_LED_DATA,
            brightness_percent: DEFAULT_BRIGHTNESS_PERCENT,
            grb_buf: [0; PANEL_PIXELS * 3],
        })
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
}

impl Display for EspDisplay {
    fn width(&self) -> u16 {
        PANEL_WIDTH
    }

    fn height(&self) -> u16 {
        PANEL_HEIGHT
    }

    fn write_frame(&mut self, pixels: &[Rgb]) -> Result<()> {
        let scale = u16::from(self.brightness_percent);
        for (idx, px) in pixels.iter().take(PANEL_PIXELS).enumerate() {
            let base = idx * 3;
            // WS2812B 전송 순서: G -> R -> B (힙 할당 없이 사전 할당 버퍼에 기록)
            self.grb_buf[base] = ((u16::from(px.g) * scale) / 100) as u8;
            self.grb_buf[base + 1] = ((u16::from(px.r) * scale) / 100) as u8;
            self.grb_buf[base + 2] = ((u16::from(px.b) * scale) / 100) as u8;
        }
        // TODO: esp-idf-hal RMT 드라이버로 self.grb_buf 전송
        Ok(())
    }

    fn set_brightness_percent(&mut self, percent: u8) -> Result<()> {
        // 0은 화면 끄기, 그 외에는 전원 보호를 위해 최대 25%로 제한
        self.brightness_percent = percent.min(MAX_BRIGHTNESS_PERCENT);
        Ok(())
    }
}