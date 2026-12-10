//! 조이스틱(ADC1 X/Y), 버튼, 결합 감지 홀센서 드라이버 (`dotbox_core::hal::InputSource` 구현).

use crate::board::{PIN_DOCK_SENSOR, PIN_JOY_BUTTON, PIN_JOY_X, PIN_JOY_Y};
use dotbox_core::Result;
use dotbox_core::hal::{InputSource, RawInput};

/// 12비트 ADC(0~4095) 중립 기본값.
const ADC_CENTER: u16 = 2048;

/// ESP32 ADC1 + GPIO 입력 드라이버.
pub struct EspInput {
    joy_x_pin: i32,
    joy_y_pin: i32,
    button_pin: i32,
    dock_sensor_pin: i32,
}

impl EspInput {
    /// 보드 핀맵으로 조이스틱·버튼·홀센서 입력을 초기화한다.
    pub fn new() -> Result<Self> {
        Ok(Self {
            joy_x_pin: PIN_JOY_X,
            joy_y_pin: PIN_JOY_Y,
            button_pin: PIN_JOY_BUTTON,
            dock_sensor_pin: PIN_DOCK_SENSOR,
        })
    }

    /// 조이스틱 X/Y 핀 번호를 돌려준다.
    pub fn joy_pins(&self) -> (i32, i32) {
        (self.joy_x_pin, self.joy_y_pin)
    }

    /// 조이스틱 버튼 핀 번호를 돌려준다.
    pub fn button_pin(&self) -> i32 {
        self.button_pin
    }

    /// 결합 감지 홀센서 핀 번호를 돌려준다.
    pub fn dock_sensor_pin(&self) -> i32 {
        self.dock_sensor_pin
    }
}

impl InputSource for EspInput {
    fn read(&mut self) -> Result<RawInput> {
        // TODO: esp-idf-hal ADC1(X/Y 0~4095)과 active-low 버튼 GPIO 읽기 연결
        Ok(RawInput {
            x: ADC_CENTER,
            y: ADC_CENTER,
            button_down: false,
        })
    }
}