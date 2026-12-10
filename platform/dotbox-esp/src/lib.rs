//! ESP32 실기기용 DotBox 실행기 (`dotbox-esp`).

pub mod board;
pub mod drivers;

use dotbox_core::Result;

/// 선택된 타겟 보드 이름을 돌려준다.
pub fn board_name() -> &'static str {
    board::BOARD_NAME
}

/// 실기기 메인 루프 진입점 (드라이버 구현 후 게임 실행기 연결 예정).
pub fn run() -> Result<()> {
    // TODO: Peripherals 초기화 → drivers(Display, InputSource, Buzzer, Link, Storage, Clock) 구성 → 엔진 루프 실행
    Ok(())
}