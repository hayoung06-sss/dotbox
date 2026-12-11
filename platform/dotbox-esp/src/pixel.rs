//! WS2812B 패널 출력 형식. 하드웨어와 무관한 순수 함수라 PC에서 테스트한다.

use dotbox_core::Rgb;
use dotbox_core::display::{PANEL_HEIGHT, PANEL_PIXELS, PANEL_WIDTH};

/// 한 프레임의 바이트 수. WS2812B는 픽셀마다 G, R, B 순서로 1바이트씩 받는다.
pub const FRAME_BYTES: usize = PANEL_PIXELS * 3;

/// 패널 안에서 LED가 이어진 순서.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wiring {
    /// 모든 행이 왼쪽에서 오른쪽으로 이어진다.
    Progressive,
    /// 지그재그. 짝수 행(0, 2, ...)은 왼쪽→오른쪽, 홀수 행은 오른쪽→왼쪽이다.
    Serpentine,
    /// 첫 행부터 뒤집힌 지그재그. 짝수 행은 오른쪽→왼쪽, 홀수 행은 왼쪽→오른쪽이다.
    /// 데이터선이 패널 오른쪽 위에서 들어오는 배치다.
    SerpentineFromRight,
}

/// DotBox 패널의 배선. 2026-12-10 팀원이 실기기(ESP32, 별캐치 게임)에서 짝수 행이 뒤집힌 지그재그임을
/// 확인했다(`docs/boards.md` 6장). 패널을 바꿔 달라지면 여기만 고친다.
pub const PANEL_WIRING: Wiring = Wiring::SerpentineFromRight;

/// 화면 좌표 `(x, y)`(왼쪽 위 원점)가 데이터선에서 몇 번째 LED인지.
pub fn led_index(x: usize, y: usize, wiring: Wiring) -> usize {
    let width = PANEL_WIDTH as usize;
    let column = match wiring {
        Wiring::Serpentine if y % 2 == 1 => width - 1 - x,
        Wiring::SerpentineFromRight if y % 2 == 0 => width - 1 - x,
        _ => x,
    };
    y * width + column
}

/// 채널 값에 밝기(0~100%)를 적용한다.
pub fn scale(value: u8, percent: u8) -> u8 {
    (u16::from(value) * u16::from(percent.min(100)) / 100) as u8
}

/// 16×16 패널 픽셀(행 우선)을 WS2812B 전송 바이트로 바꾼다. 할당하지 않는다.
pub fn encode_frame(pixels: &[Rgb], percent: u8, wiring: Wiring, out: &mut [u8; FRAME_BYTES]) {
    let width = PANEL_WIDTH as usize;
    for y in 0..PANEL_HEIGHT as usize {
        for x in 0..width {
            let color = pixels.get(y * width + x).copied().unwrap_or(Rgb::BLACK);
            let at = led_index(x, y, wiring) * 3;
            out[at] = scale(color.g, percent);
            out[at + 1] = scale(color.r, percent);
            out[at + 2] = scale(color.b, percent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serpentine_reverses_odd_rows() {
        assert_eq!(led_index(0, 0, Wiring::Serpentine), 0);
        assert_eq!(led_index(15, 0, Wiring::Serpentine), 15);
        assert_eq!(led_index(0, 1, Wiring::Serpentine), 31);
        assert_eq!(led_index(15, 1, Wiring::Serpentine), 16);
        assert_eq!(led_index(0, 1, Wiring::Progressive), 16);
    }

    #[test]
    fn serpentine_from_right_reverses_even_rows() {
        assert_eq!(led_index(0, 0, Wiring::SerpentineFromRight), 15);
        assert_eq!(led_index(15, 0, Wiring::SerpentineFromRight), 0);
        assert_eq!(led_index(0, 1, Wiring::SerpentineFromRight), 16);
        assert_eq!(led_index(0, 2, Wiring::SerpentineFromRight), 47);
    }

    #[test]
    fn every_led_is_used_once() {
        for wiring in [
            Wiring::Progressive,
            Wiring::Serpentine,
            Wiring::SerpentineFromRight,
        ] {
            let mut seen = [false; PANEL_PIXELS];
            for y in 0..16 {
                for x in 0..16 {
                    let i = led_index(x, y, wiring);
                    assert!(!seen[i]);
                    seen[i] = true;
                }
            }
        }
    }

    #[test]
    fn scale_limits_brightness() {
        assert_eq!(scale(255, 100), 255);
        assert_eq!(scale(255, 20), 51);
        assert_eq!(scale(255, 0), 0);
        assert_eq!(scale(255, 200), 255);
    }

    #[test]
    fn frame_is_grb_in_wiring_order() {
        let mut pixels = [Rgb::BLACK; PANEL_PIXELS];
        pixels[16] = Rgb::new(100, 50, 10); // (0, 1): 지그재그에서 31번째 LED
        let mut out = [0xAA; FRAME_BYTES];
        encode_frame(&pixels, 100, Wiring::Serpentine, &mut out);
        assert_eq!(&out[31 * 3..32 * 3], &[50, 100, 10]);
        assert_eq!(out.iter().filter(|&&b| b != 0).count(), 3);
    }
}
