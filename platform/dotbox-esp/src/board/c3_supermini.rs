//! ESP32-C3 Super Mini (RISC-V) 핀맵.
//! ADC2(GPIO5)는 Wi-Fi/ESP-NOW와 동시 사용 불가하므로 ADC1(GPIO0~4)만 사용한다.

/// 보드 이름.
pub const BOARD_NAME: &str = "esp32-c3-supermini";

/// WS2812B 16×16 RGB 매트릭스 데이터 핀 (DIN).
pub const PIN_LED_DATA: i32 = 6;

/// 조이스틱 X축 (ADC1).
pub const PIN_JOY_X: i32 = 0;

/// 조이스틱 Y축 (ADC1).
pub const PIN_JOY_Y: i32 = 1;

/// 조이스틱 버튼 (내부 풀업, active-low).
pub const PIN_JOY_BUTTON: i32 = 3;

/// 수동 부저 (LEDC PWM).
pub const PIN_BUZZER: i32 = 4;

/// 결합 감지 홀센서 (선택 사항).
pub const PIN_DOCK_SENSOR: i32 = 7;

/// 연결 상태 단색 LED.
pub const PIN_STATUS_LED: i32 = 10;