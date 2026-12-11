//! 수동 부저. LEDC PWM으로 듀티 50%의 구형파를 낸다.

use dotbox_core::hal::Buzzer;
use dotbox_core::{Error, Result};
use esp_idf_svc::sys;

use super::esp;

const MODE: sys::ledc_mode_t = sys::ledc_mode_t_LEDC_LOW_SPEED_MODE;
const TIMER: sys::ledc_timer_t = sys::ledc_timer_t_LEDC_TIMER_0;
const CHANNEL: sys::ledc_channel_t = sys::ledc_channel_t_LEDC_CHANNEL_0;
/// 10비트 듀티의 50%.
const HALF_DUTY: u32 = 1 << 9;

pub struct LedcBuzzer {
    sounding: bool,
}

impl LedcBuzzer {
    pub fn new(gpio: u8) -> Result<Self> {
        let mut timer: sys::ledc_timer_config_t = unsafe { core::mem::zeroed() };
        timer.speed_mode = MODE;
        timer.duty_resolution = sys::ledc_timer_bit_t_LEDC_TIMER_10_BIT;
        timer.timer_num = TIMER;
        timer.freq_hz = 1000;
        timer.clk_cfg = sys::soc_periph_ledc_clk_src_legacy_t_LEDC_AUTO_CLK;
        esp(unsafe { sys::ledc_timer_config(&timer) }, "부저 타이머")?;

        let mut channel: sys::ledc_channel_config_t = unsafe { core::mem::zeroed() };
        channel.gpio_num = gpio.into();
        channel.speed_mode = MODE;
        channel.channel = CHANNEL;
        channel.intr_type = sys::ledc_intr_type_t_LEDC_INTR_DISABLE;
        channel.timer_sel = TIMER;
        channel.duty = 0;
        esp(unsafe { sys::ledc_channel_config(&channel) }, "부저 채널")?;
        Ok(Self { sounding: false })
    }

    fn set_duty(&mut self, duty: u32) -> Result<()> {
        esp(
            unsafe { sys::ledc_set_duty(MODE, CHANNEL, duty) },
            "부저 듀티",
        )?;
        esp(
            unsafe { sys::ledc_update_duty(MODE, CHANNEL) },
            "부저 듀티 갱신",
        )
    }
}

impl Buzzer for LedcBuzzer {
    fn play_tone(&mut self, freq_hz: u32) -> Result<()> {
        if freq_hz == 0 {
            return self.stop();
        }
        if sys::EspError::convert(unsafe { sys::ledc_set_freq(MODE, TIMER, freq_hz) }).is_err() {
            // 타이머가 낼 수 없는 주파수다.
            return Err(Error::InvalidArgument);
        }
        self.set_duty(HALF_DUTY)?;
        self.sounding = true;
        Ok(())
    }

    fn stop(&mut self) -> Result<()> {
        if self.sounding {
            self.set_duty(0)?;
            self.sounding = false;
        }
        Ok(())
    }
}
