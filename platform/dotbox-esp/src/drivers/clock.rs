//! 단조 증가 시스템 시계 드라이버 (`dotbox_core::hal::Clock` 구현).

use std::time::Instant;

use dotbox_core::hal::Clock;

/// ESP32 단조 시계 드라이버.
pub struct EspClock {
    started_at: Instant,
}

impl Default for EspClock {
    fn default() -> Self {
        Self::new()
    }
}

impl EspClock {
    /// 현재 시각을 기준으로 시계를 초기화한다.
    pub fn new() -> Self {
        Self {
            started_at: Instant::now(),
        }
    }
}

impl Clock for EspClock {
    fn now_ms(&self) -> u32 {
        // 약 49.7일마다 u32 범위에서 자연스럽게 0으로 래핑된다
        self.started_at.elapsed().as_millis() as u32
    }
}