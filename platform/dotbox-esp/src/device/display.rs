//! WS2812B 16×16 패널. RMT 송신 채널과 바이트 인코더로 출력한다.

use dotbox_core::display::{PANEL_HEIGHT, PANEL_WIDTH};
use dotbox_core::hal::{Display, Rgb};
use dotbox_core::{Error, Result};
use esp_idf_svc::sys;

use super::esp;
use crate::pixel::{self, FRAME_BYTES, PANEL_WIRING};

/// RMT 분해능 10 MHz(0.1 µs 단위).
const RESOLUTION_HZ: u32 = 10_000_000;
/// WS2812B 비트 시간(0.1 µs 단위). 0: 0.3 µs 높음 + 0.9 µs 낮음, 1: 0.9 µs 높음 + 0.3 µs 낮음.
const BIT0: (u16, u16) = (3, 9);
const BIT1: (u16, u16) = (9, 3);
/// 한 프레임 전송을 기다리는 최대 시간. 768바이트는 약 7.4 ms 걸린다.
const TX_TIMEOUT_MS: i32 = 50;
/// RMT 채널 메모리(심볼 수). 칩마다 다르다(ESP32는 64, C3·S3·C6은 48).
const MEM_BLOCK_SYMBOLS: usize = sys::SOC_RMT_MEM_WORDS_PER_CHANNEL as usize;

pub struct Ws2812 {
    channel: sys::rmt_channel_handle_t,
    encoder: sys::rmt_encoder_handle_t,
    /// 전송 중인 프레임. 다음 프레임을 쓰기 전에 전송이 끝나기를 기다린다.
    frame: [u8; FRAME_BYTES],
    sending: bool,
    brightness_percent: u8,
}

/// RMT 심볼 하나: 높음 `high` 틱, 낮음 `low` 틱.
/// 비트 배치는 duration0(15) | level0(1) | duration1(15) | level1(1)이다.
fn symbol((high, low): (u16, u16)) -> sys::rmt_symbol_word_t {
    sys::rmt_symbol_word_t {
        val: u32::from(high) | (1 << 15) | (u32::from(low) << 16),
    }
}

impl Ws2812 {
    pub fn new(gpio: u8) -> Result<Self> {
        let mut config: sys::rmt_tx_channel_config_t = unsafe { core::mem::zeroed() };
        config.gpio_num = gpio.into();
        config.clk_src = sys::soc_periph_rmt_clk_src_t_RMT_CLK_SRC_DEFAULT;
        config.resolution_hz = RESOLUTION_HZ;
        config.mem_block_symbols = MEM_BLOCK_SYMBOLS;
        config.trans_queue_depth = 1;
        let mut channel = core::ptr::null_mut();
        esp(
            unsafe { sys::rmt_new_tx_channel(&config, &mut channel) },
            "LED RMT 채널",
        )?;

        let mut encoder_config: sys::rmt_bytes_encoder_config_t = unsafe { core::mem::zeroed() };
        encoder_config.bit0 = symbol(BIT0);
        encoder_config.bit1 = symbol(BIT1);
        encoder_config.flags.set_msb_first(1);
        let mut encoder = core::ptr::null_mut();
        esp(
            unsafe { sys::rmt_new_bytes_encoder(&encoder_config, &mut encoder) },
            "LED 인코더",
        )?;
        esp(unsafe { sys::rmt_enable(channel) }, "LED RMT 활성화")?;

        Ok(Self {
            channel,
            encoder,
            frame: [0; FRAME_BYTES],
            sending: false,
            brightness_percent: 0,
        })
    }

    fn wait_done(&mut self) -> Result<()> {
        if self.sending {
            esp(
                unsafe { sys::rmt_tx_wait_all_done(self.channel, TX_TIMEOUT_MS) },
                "LED 전송 대기",
            )?;
            self.sending = false;
        }
        Ok(())
    }
}

impl Display for Ws2812 {
    fn width(&self) -> u16 {
        PANEL_WIDTH
    }

    fn height(&self) -> u16 {
        PANEL_HEIGHT
    }

    fn write_frame(&mut self, pixels: &[Rgb]) -> Result<()> {
        if pixels.len() != usize::from(PANEL_WIDTH) * usize::from(PANEL_HEIGHT) {
            return Err(Error::InvalidArgument);
        }
        // 이전 프레임 전송이 끝나야 버퍼를 다시 쓸 수 있다. 전송은 루프와 겹쳐 진행된다.
        self.wait_done()?;
        pixel::encode_frame(
            pixels,
            self.brightness_percent,
            PANEL_WIRING,
            &mut self.frame,
        );
        let transmit: sys::rmt_transmit_config_t = unsafe { core::mem::zeroed() };
        esp(
            unsafe {
                sys::rmt_transmit(
                    self.channel,
                    self.encoder,
                    self.frame.as_ptr().cast(),
                    FRAME_BYTES,
                    &transmit,
                )
            },
            "LED 전송",
        )?;
        self.sending = true;
        Ok(())
    }

    fn set_brightness_percent(&mut self, percent: u8) -> Result<()> {
        if percent > 100 {
            return Err(Error::InvalidArgument);
        }
        self.brightness_percent = percent;
        Ok(())
    }
}
