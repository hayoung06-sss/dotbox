//! 수동 부저 LEDC PWM 드라이버 (`dotbox_core::hal::Buzzer` 구현).

use crate::board::PIN_BUZZER;
use dotbox_core::Result;
use dotbox_core::hal::Buzzer;

/// ESP32 LEDC PWM 기반 단음 부저 드라이버.
pub struct EspBuzzer {
    pin: i32,
    current_freq_hz: u32,
}

impl EspBuzzer {
    /// 보드 핀맵(`PIN_BUZZER`)으로 부저 드라이버를 초기화한다.
    pub fn new() -> Result<Self> {
        Ok(Self {
            pin: PIN_BUZZER,
            current_freq_hz: 0,
        })
    }

    /// 부저 핀 번호를 돌려준다.
    pub fn pin(&self) -> i32 {
        self.pin
    }

    /// 현재 출력 중인 주파수(Hz, 0이면 무음)를 돌려준다.
    pub fn current_freq_hz(&self) -> u32 {
        self.current_freq_hz
    }

    /// 지정한 주파수(Hz)로 음을 출력한다. 0이면 소리를 끈다.
    fn set_tone(&mut self, freq_hz: u32) -> Result<()> {
        self.current_freq_hz = freq_hz;
        // TODO: esp-idf-hal LedcDriver로 주파수 및 듀티비(50% / 0%) 반영
        Ok(())
    }
}

impl Buzzer for EspBuzzer {
    fn play_tone(&mut self, freq_hz: u32) -> Result<()> {
        self.set_tone(freq_hz)
    }

    fn stop(&mut self) -> Result<()> {
        self.set_tone(0)
    }
}