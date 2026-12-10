//! 타겟 보드별 하드웨어 핀맵 선택 및 가변 핀 할당 모듈.

#[cfg(all(feature = "board-wroom32d", feature = "board-c3-supermini"))]
compile_error!("`board-wroom32d`와 `board-c3-supermini` feature는 동시에 켤 수 없습니다.");

#[cfg(not(any(feature = "board-wroom32d", feature = "board-c3-supermini")))]
compile_error!("보드 feature(`board-wroom32d` 또는 `board-c3-supermini`)를 하나 선택해야 합니다.");

#[cfg(feature = "board-wroom32d")]
mod wroom32d;
#[cfg(feature = "board-wroom32d")]
pub use wroom32d::*;

#[cfg(feature = "board-c3-supermini")]
mod c3_supermini;
#[cfg(feature = "board-c3-supermini")]
pub use c3_supermini::*;

use dotbox_core::{Error, Result};
use esp_idf_hal::gpio::{AnyIOPin, Pins};

/// 실기기 각 기능에 할당되는 GPIO 핀맵.
///
/// 기본값(`PinMap::default()`)은 선택된 보드의 표준 핀맵이며,
/// 구조체 갱신이나 `with_*` 빌더 메서드로 원하는 핀에 기능을 자유롭게 재배치할 수 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinMap {
    /// WS2812B 16×16 RGB 매트릭스 데이터 핀 (DIN).
    pub led_data: i32,
    /// 조이스틱 X축 (Wi-Fi/ESP-NOW와 충돌하지 않도록 ADC1 핀만 사용).
    pub joy_x: i32,
    /// 조이스틱 Y축 (ADC1 핀만 사용).
    pub joy_y: i32,
    /// 조이스틱 버튼 (내부 풀업, active-low).
    pub joy_button: i32,
    /// 수동 부저 (LEDC PWM).
    pub buzzer: i32,
    /// 결합 감지 홀센서 (내부 풀업, active-low).
    pub dock_sensor: i32,
    /// 연결 상태 단색 LED.
    pub status_led: i32,
}

impl Default for PinMap {
    fn default() -> Self {
        Self::default_for_board()
    }
}

impl PinMap {
    /// 선택된 보드의 기본 핀맵을 돌려준다.
    pub const fn default_for_board() -> Self {
        Self {
            led_data: PIN_LED_DATA,
            joy_x: PIN_JOY_X,
            joy_y: PIN_JOY_Y,
            joy_button: PIN_JOY_BUTTON,
            buzzer: PIN_BUZZER,
            dock_sensor: PIN_DOCK_SENSOR,
            status_led: PIN_STATUS_LED,
        }
    }

    pub const fn with_led_data(mut self, pin: i32) -> Self {
        self.led_data = pin;
        self
    }

    pub const fn with_joy_x(mut self, pin: i32) -> Self {
        self.joy_x = pin;
        self
    }

    pub const fn with_joy_y(mut self, pin: i32) -> Self {
        self.joy_y = pin;
        self
    }

    pub const fn with_joy_button(mut self, pin: i32) -> Self {
        self.joy_button = pin;
        self
    }

    pub const fn with_buzzer(mut self, pin: i32) -> Self {
        self.buzzer = pin;
        self
    }

    pub const fn with_dock_sensor(mut self, pin: i32) -> Self {
        self.dock_sensor = pin;
        self
    }

    pub const fn with_status_led(mut self, pin: i32) -> Self {
        self.status_led = pin;
        self
    }

    /// 서로 다른 기능에 같은 GPIO 번호가 중복 지정되지 않았는지 검사한다.
    pub fn validate(&self) -> Result<()> {
        let all = [
            self.led_data,
            self.joy_x,
            self.joy_y,
            self.joy_button,
            self.buzzer,
            self.dock_sensor,
            self.status_led,
        ];
        for i in 0..all.len() {
            if all[i] < 0 {
                return Err(Error::InvalidArgument);
            }
            for j in (i + 1)..all.len() {
                if all[i] == all[j] {
                    return Err(Error::InvalidArgument);
                }
            }
        }
        Ok(())
    }
}

/// 런타임에 GPIO 번호로 `AnyIOPin`을 안전하게 꺼내 쓸 수 있는 핀 풀.
pub(crate) struct PinPool {
    slots: [Option<AnyIOPin>; 40],
}

impl PinPool {
    #[cfg(feature = "board-wroom32d")]
    pub(crate) fn new(pins: Pins) -> Self {
        let mut slots: [Option<AnyIOPin>; 40] = std::array::from_fn(|_| None);
        slots[2] = Some(pins.gpio2.into());
        slots[4] = Some(pins.gpio4.into());
        slots[5] = Some(pins.gpio5.into());
        slots[12] = Some(pins.gpio12.into());
        slots[13] = Some(pins.gpio13.into());
        slots[14] = Some(pins.gpio14.into());
        slots[15] = Some(pins.gpio15.into());
        slots[16] = Some(pins.gpio16.into());
        slots[17] = Some(pins.gpio17.into());
        slots[18] = Some(pins.gpio18.into());
        slots[19] = Some(pins.gpio19.into());
        slots[21] = Some(pins.gpio21.into());
        slots[22] = Some(pins.gpio22.into());
        slots[23] = Some(pins.gpio23.into());
        slots[25] = Some(pins.gpio25.into());
        slots[26] = Some(pins.gpio26.into());
        slots[27] = Some(pins.gpio27.into());
        slots[32] = Some(pins.gpio32.into());
        slots[33] = Some(pins.gpio33.into());
        Self { slots }
    }

    #[cfg(feature = "board-c3-supermini")]
    pub(crate) fn new(pins: Pins) -> Self {
        let mut slots: [Option<AnyIOPin>; 40] = std::array::from_fn(|_| None);
        slots[0] = Some(pins.gpio0.into());
        slots[1] = Some(pins.gpio1.into());
        slots[2] = Some(pins.gpio2.into());
        slots[3] = Some(pins.gpio3.into());
        slots[4] = Some(pins.gpio4.into());
        slots[5] = Some(pins.gpio5.into());
        slots[6] = Some(pins.gpio6.into());
        slots[7] = Some(pins.gpio7.into());
        slots[8] = Some(pins.gpio8.into());
        slots[9] = Some(pins.gpio9.into());
        slots[10] = Some(pins.gpio10.into());
        slots[20] = Some(pins.gpio20.into());
        slots[21] = Some(pins.gpio21.into());
        Self { slots }
    }

    /// 지정한 GPIO 번호의 입출력 핀을 꺼낸다. 지원하지 않거나 이미 사용 중이면 `InvalidArgument`.
    pub(crate) fn take_io(&mut self, pin: i32) -> Result<AnyIOPin> {
        let index = usize::try_from(pin).map_err(|_| Error::InvalidArgument)?;
        let slot = self.slots.get_mut(index).ok_or(Error::InvalidArgument)?;
        slot.take().ok_or(Error::InvalidArgument)
    }

    /// ADC 전용 등 다른 드라이버가 쓰는 핀이 입출력 풀에 있으면 점유 표시해 중복 할당을 막는다.
    pub(crate) fn reserve_if_present(&mut self, pin: i32) {
        if let Ok(index) = usize::try_from(pin)
            && let Some(slot) = self.slots.get_mut(index)
        {
            let _ = slot.take();
        }
    }
}