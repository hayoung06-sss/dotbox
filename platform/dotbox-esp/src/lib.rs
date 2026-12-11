//! DotBox 엔진의 ESP32 실행기.
//!
//! 게임 펌웨어의 `main`에서 [`run`]을 부른다. 두 모듈(왼쪽/오른쪽)에 같은 이미지를 굽고,
//! 역할은 플래시의 역할 레코드(`docs/pairing.md` 2장)로 정한다.
//!
//! ```ignore
//! fn main() {
//!     dotbox_esp::run(my_game::MyGame::new);
//! }
//! ```
//!
//! 보드는 빌드할 때 환경 변수 `DOTBOX_BOARD`로 정한다(`docs/boards.md`). `dotbox build --board`가 넘긴다.
//! 장치 코드는 ESP-IDF 타겟에서만 컴파일하고, 하드웨어와 무관한 변환 로직([`pixel`])은 PC에서 테스트한다.

pub mod pixel;

#[cfg(target_os = "espidf")]
mod device;

#[cfg(target_os = "espidf")]
pub use device::run;
