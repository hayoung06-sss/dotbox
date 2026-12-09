//! 보드 프로필.
//!
//! 펌웨어를 어느 보드용으로 빌드할지 정한다(`docs/boards.md`). 호스트 도구(`dotbox build`)가 보드를 고르고
//! 빌드 환경 변수 [`BOARD_ENV`]로 넘기면, 기기 실행기(`dotbox-esp`)가 같은 목록에서 핀맵을 찾는다.

/// 펌웨어 빌드에 보드 id를 넘기는 환경 변수 이름.
pub const BOARD_ENV: &str = "DOTBOX_BOARD";

/// ESP 칩 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Chip {
    Esp32,
    Esp32S3,
    Esp32C3,
    Esp32C6,
}

impl Chip {
    /// 모든 칩. 펌웨어 템플릿은 이 칩들의 Rust 타겟을 모두 설정해 둔다.
    pub const ALL: [Self; 4] = [Self::Esp32, Self::Esp32S3, Self::Esp32C3, Self::Esp32C6];

    /// ESP-IDF 칩 이름(`MCU` 환경 변수, espflash `--chip` 값).
    pub const fn mcu(self) -> &'static str {
        match self {
            Self::Esp32 => "esp32",
            Self::Esp32S3 => "esp32s3",
            Self::Esp32C3 => "esp32c3",
            Self::Esp32C6 => "esp32c6",
        }
    }

    /// Rust 타겟 트리플(std, ESP-IDF).
    pub const fn rust_target(self) -> &'static str {
        match self {
            Self::Esp32 => "xtensa-esp32-espidf",
            Self::Esp32S3 => "xtensa-esp32s3-espidf",
            Self::Esp32C3 => "riscv32imc-esp-espidf",
            Self::Esp32C6 => "riscv32imac-esp-espidf",
        }
    }
}

/// 한 모듈의 핀 배치(GPIO 번호).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pins {
    /// WS2812B 데이터 입력.
    pub led_data: u8,
    /// 조이스틱 X/Y. ADC1 채널이어야 한다(ADC2는 Wi-Fi와 함께 쓸 수 없다).
    pub joystick_x: u8,
    pub joystick_y: u8,
    /// 조이스틱 버튼. 내부 풀업, active-low.
    pub button: u8,
    /// 수동 부저(LEDC PWM).
    pub buzzer: u8,
    /// 결합 감지 홀센서(선택).
    pub dock_sensor: Option<u8>,
    /// 연결 상태 LED(선택).
    pub status_led: Option<u8>,
}

/// 보드 프로필.
#[derive(Debug, PartialEq, Eq)]
pub struct Board {
    /// 명령줄과 환경 변수에서 쓰는 이름. ASCII 소문자, 숫자, `-`.
    pub id: &'static str,
    /// 사람이 읽는 이름.
    pub name: &'static str,
    pub chip: Chip,
    /// 플래시 용량(MB). 파티션 테이블(`docs/cli.md` 5.3)이 이 크기를 가정한다.
    pub flash_mb: u8,
    /// DotBox 핀 배치. `None`이면 칩만 정한 범용 프로필이고, 빌드만 할 수 있다.
    pub pins: Option<Pins>,
}

/// 지원하는 보드. 첫 항목이 기본값이다.
pub static BOARDS: [Board; 4] = [
    Board {
        id: "esp32-devkitc-v4",
        name: "ESP32-DevKitC V4 (WROOM-32D)",
        chip: Chip::Esp32,
        flash_mb: 4,
        // "DotBox 게임기 스펙" 탭 기준. 상태 LED는 제안 값이다.
        pins: Some(Pins {
            led_data: 13,
            joystick_x: 32,
            joystick_y: 33,
            button: 25,
            buzzer: 14,
            dock_sensor: Some(26),
            status_led: Some(27),
        }),
    },
    Board {
        id: "esp32c3-super-mini",
        name: "ESP32-C3 Super Mini",
        chip: Chip::Esp32C3,
        flash_mb: 4,
        // 제안 값(docs/boards.md 3.2). ADC1은 GPIO0~4뿐이고 GPIO2/8/9는 스트래핑 핀이다.
        pins: Some(Pins {
            led_data: 10,
            joystick_x: 0,
            joystick_y: 1,
            button: 3,
            buzzer: 5,
            dock_sensor: Some(6),
            status_led: Some(7),
        }),
    },
    Board {
        id: "esp32s3",
        name: "ESP32-S3 (범용, 핀맵 없음)",
        chip: Chip::Esp32S3,
        flash_mb: 4,
        pins: None,
    },
    Board {
        id: "esp32c6",
        name: "ESP32-C6 (범용, 핀맵 없음)",
        chip: Chip::Esp32C6,
        flash_mb: 4,
        pins: None,
    },
];

/// 기본 보드. 하드웨어 기준 보드다.
pub fn default_board() -> &'static Board {
    &BOARDS[0]
}

/// id로 보드를 찾는다.
pub fn find(id: &str) -> Option<&'static Board> {
    BOARDS.iter().find(|board| board.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_hardware_reference_board() {
        let board = default_board();
        assert_eq!(board.id, "esp32-devkitc-v4");
        assert_eq!(board.chip, Chip::Esp32);
        assert_eq!(board.pins.map(|p| p.led_data), Some(13));
    }

    #[test]
    fn ids_are_unique_and_well_formed() {
        for (i, board) in BOARDS.iter().enumerate() {
            assert!(
                board
                    .id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{}",
                board.id
            );
            assert!(BOARDS[i + 1..].iter().all(|other| other.id != board.id));
            assert_eq!(find(board.id), Some(board));
        }
        assert_eq!(find("esp8266"), None);
    }

    #[test]
    fn every_chip_has_a_board() {
        for chip in Chip::ALL {
            assert!(BOARDS.iter().any(|b| b.chip == chip), "{chip:?}");
        }
    }

    #[test]
    fn pins_do_not_collide() {
        for board in &BOARDS {
            let Some(p) = board.pins else { continue };
            let mut used = vec![p.led_data, p.joystick_x, p.joystick_y, p.button, p.buzzer];
            used.extend(p.dock_sensor);
            used.extend(p.status_led);
            let count = used.len();
            used.sort_unstable();
            used.dedup();
            assert_eq!(used.len(), count, "{}", board.id);
        }
    }

    #[test]
    fn joystick_uses_adc1() {
        // ADC1 핀: ESP32는 GPIO32~39, ESP32-C3는 GPIO0~4.
        let is_adc1 = |chip: Chip, gpio: u8| match chip {
            Chip::Esp32 => (32..=39).contains(&gpio),
            Chip::Esp32C3 => gpio <= 4,
            Chip::Esp32S3 => (1..=10).contains(&gpio),
            Chip::Esp32C6 => gpio <= 6,
        };
        for board in &BOARDS {
            if let Some(p) = board.pins {
                assert!(is_adc1(board.chip, p.joystick_x), "{}", board.id);
                assert!(is_adc1(board.chip, p.joystick_y), "{}", board.id);
            }
        }
    }

    #[test]
    fn targets_match_chips() {
        assert_eq!(Chip::Esp32.rust_target(), "xtensa-esp32-espidf");
        assert_eq!(Chip::Esp32C3.mcu(), "esp32c3");
        assert!(Chip::Esp32C6.rust_target().starts_with("riscv32imac"));
    }
}
