//! 연결 상태 LED(`docs/pairing.md` 4.2). 패턴은 `LinkState::status_led_on`이 정한다.

use dotbox_core::Result;
use esp_idf_svc::sys;

use super::esp;

pub struct StatusLed {
    gpio: sys::gpio_num_t,
    lit: bool,
}

impl StatusLed {
    pub fn new(gpio: u8) -> Result<Self> {
        let gpio = sys::gpio_num_t::from(gpio);
        unsafe {
            esp(sys::gpio_reset_pin(gpio), "상태 LED 핀")?;
            esp(
                sys::gpio_set_direction(gpio, sys::gpio_mode_t_GPIO_MODE_OUTPUT),
                "상태 LED 핀 방향",
            )?;
            esp(sys::gpio_set_level(gpio, 0), "상태 LED")?;
        }
        Ok(Self { gpio, lit: false })
    }

    pub fn set(&mut self, lit: bool) -> Result<()> {
        if lit != self.lit {
            esp(
                unsafe { sys::gpio_set_level(self.gpio, u32::from(lit)) },
                "상태 LED",
            )?;
            self.lit = lit;
        }
        Ok(())
    }
}
