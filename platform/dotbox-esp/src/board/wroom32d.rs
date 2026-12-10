//! ESP32-WROOM-32D (원본 ESP32, Xtensa) 핀맵.
//! 기준: 루트 `CLAUDE.md` 하드웨어 절.

/// 보드 이름.
pub const BOARD_NAME: &str = "esp32-wroom-32d";

/// WS2812B 16×16 RGB 매트릭스 데이터 핀 (DIN).
pub const PIN_LED_DATA: i32 = 13;

/// 조이스틱 X축 (ADC1 전용 — Wi-Fi/ESP-NOW와 충돌 방지).
pub const PIN_JOY_X: i32 = 32;

/// 조이스틱 Y축 (ADC1 전용).
pub const PIN_JOY_Y: i32 = 33;

/// 조이스틱 버튼 (내부 풀업, active-low).
pub const PIN_JOY_BUTTON: i32 = 25;

/// 수동 부저 (LEDC PWM, 왼쪽 모듈 필수).
pub const PIN_BUZZER: i32 = 14;

/// 결합 감지 홀센서 (선택 사항).
pub const PIN_DOCK_SENSOR: i32 = 26;

/// 연결 상태 단색 LED (제안 핀, 스트래핑 핀 회피).
pub const PIN_STATUS_LED: i32 = 27;