//! 지원하는 ESP32 타겟 보드 정의와 빌드 메타데이터 매핑.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// 지원하는 ESP32 실기기 보드 종류.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Board {
    /// 원본 ESP32 (Xtensa, 기본값).
    #[default]
    #[serde(rename = "esp32-wroom-32d")]
    Esp32Wroom32d,
    /// ESP32-C3 Super Mini (RISC-V).
    #[serde(rename = "esp32-c3-supermini")]
    Esp32C3SuperMini,
}

impl Board {
    /// 지원하는 모든 보드 목록.
    pub const ALL: [Self; 2] = [Self::Esp32Wroom32d, Self::Esp32C3SuperMini];

    /// `dotbox.toml`과 CLI 인자에서 쓰는 식별 문자열.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Esp32Wroom32d => "esp32-wroom-32d",
            Self::Esp32C3SuperMini => "esp32-c3-supermini",
        }
    }

    /// 대화형 UI·안내문에 표시할 보드 이름.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Esp32Wroom32d => "ESP32-WROOM-32D (원본 ESP32, 기본)",
            Self::Esp32C3SuperMini => "ESP32-C3 Super Mini (RISC-V)",
        }
    }

    /// `.cargo/config.toml`에 기록할 Cargo 타겟 트리플.
    pub const fn cargo_target(self) -> &'static str {
        match self {
            Self::Esp32Wroom32d => "xtensa-esp32-espidf",
            Self::Esp32C3SuperMini => "riscv32imc-esp-espidf",
        }
    }

    /// ESP-IDF 빌드 환경 변수(`MCU`) 값.
    pub const fn mcu(self) -> &'static str {
        match self {
            Self::Esp32Wroom32d => "esp32",
            Self::Esp32C3SuperMini => "esp32c3",
        }
    }

    /// `rust-toolchain.toml`에 기록할 툴체인 채널.
    pub const fn toolchain_channel(self) -> &'static str {
        match self {
            Self::Esp32Wroom32d => "esp",
            Self::Esp32C3SuperMini => "nightly",
        }
    }

    /// `dotbox-esp` 크레이트에서 활성화할 보드 feature 이름.
    pub const fn esp_feature(self) -> &'static str {
        match self {
            Self::Esp32Wroom32d => "board-wroom32d",
            Self::Esp32C3SuperMini => "board-c3-supermini",
        }
    }
}

impl fmt::Display for Board {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Board {
    type Err = crate::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim() {
            "esp32-wroom-32d" => Ok(Self::Esp32Wroom32d),
            "esp32-c3-supermini" => Ok(Self::Esp32C3SuperMini),
            other => Err(crate::Error::new(format!(
                "지원하지 않는 보드입니다: '{other}' (가능한 값: esp32-wroom-32d, esp32-c3-supermini)"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_board_is_wroom32d() {
        let board = Board::default();
        assert_eq!(board, Board::Esp32Wroom32d);
        assert_eq!(board.cargo_target(), "xtensa-esp32-espidf");
        assert_eq!(board.mcu(), "esp32");
        assert_eq!(board.toolchain_channel(), "esp");
        assert_eq!(board.esp_feature(), "board-wroom32d");
    }

    #[test]
    fn c3_supermini_metadata_is_riscv() {
        let board = Board::Esp32C3SuperMini;
        assert_eq!(board.cargo_target(), "riscv32imc-esp-espidf");
        assert_eq!(board.mcu(), "esp32c3");
        assert_eq!(board.toolchain_channel(), "nightly");
        assert_eq!(board.esp_feature(), "board-c3-supermini");
    }

    #[test]
    fn from_str_parses_known_boards_and_rejects_unknown() {
        assert_eq!(
            "esp32-wroom-32d".parse::<Board>().unwrap(),
            Board::Esp32Wroom32d
        );
        assert_eq!(
            "esp32-c3-supermini".parse::<Board>().unwrap(),
            Board::Esp32C3SuperMini
        );
        assert!("esp32-s3".parse::<Board>().is_err());
    }
}
