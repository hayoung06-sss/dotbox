//! 타겟 보드별 하드웨어 핀맵 선택 모듈.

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