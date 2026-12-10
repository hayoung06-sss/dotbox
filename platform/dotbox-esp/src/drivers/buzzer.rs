//! 수동 부저 LEDC PWM 드라이버 (`dotbox_core::hal::Buzzer` 구현).

use dotbox_core::hal::Buzzer;
use dotbox_core::{Error, Result};
use esp_idf_hal::gpio::OutputPin;
use esp_idf_hal::ledc::config::TimerConfig;
use esp_idf_hal::ledc::{CHANNEL0, LedcDriver, LedcTimerDriver, Resolution, TIMER0};
use esp_idf_hal::peripheral::Peripheral;
use esp_idf_hal::units::Hertz;

/// ESP32 LEDC PWM 기반 단음 부저 드라이버.
pub struct EspBuzzer<'d> {
    driver: LedcDriver<'d>,
    pin: i32,
    current_freq_hz: u32,
}

impl<'d> EspBuzzer<'d> {
    /// LEDC `TIMER0`/`CHANNEL0`과 부저 핀으로 부저 드라이버를 초기화한다.
    pub fn new(
        timer: impl Peripheral<P = TIMER0> + 'd,
        channel: impl Peripheral<P = CHANNEL0> + 'd,
        pin: impl Peripheral<P = impl OutputPin> + 'd,
        pin_num: i32,
    ) -> Result<Self> {
        let timer_cfg = TimerConfig::new()
            .frequency(Hertz(1000))
            .resolution(Resolution::Bits10);
        let timer_driver = LedcTimerDriver::new(timer, &timer_cfg).map_err(|_| Error::Io)?;
        let mut driver = LedcDriver::new(channel, timer_driver, pin).map_err(|_| Error::Io)?;
        driver.set_duty(0).map_err(|_| Error::Io)?;

        Ok(Self {
            driver,
            pin: pin_num,
            current_freq_hz: 0,
        })
    }

    /// 부저 핀 번호를 돌려준다.
    pub fn pin(&self) -> i32 {
        self.pin
    }

    /// 현재 출력 중인 주파수(Hz, 0이면 무음)를 돌려준다.
    pub fn current_freq_hz(&self) -> u32 {
        self.current_freq_hz
    }

    /// 지정한 주파수(Hz)로 음을 출력한다. 0이면 소리를 끈다.
    fn set_tone(&mut self, freq_hz: u32) -> Result<()> {
        if freq_hz == 0 {
            self.current_freq_hz = 0;
            self.driver.set_duty(0).map_err(|_| Error::Io)?;
            return Ok(());
        }

        if self.current_freq_hz != freq_hz {
            let err = unsafe {
                esp_idf_sys::ledc_set_freq(
                    esp_idf_sys::ledc_mode_t_LEDC_LOW_SPEED_MODE,
                    esp_idf_sys::ledc_timer_t_LEDC_TIMER_0,
                    freq_hz,
                )
            };
            if err != esp_idf_sys::ESP_OK {
                return Err(Error::Io);
            }
            self.current_freq_hz = freq_hz;
        }

        let duty = self.driver.get_max_duty() / 2;
        self.driver.set_duty(duty).map_err(|_| Error::Io)?;
        Ok(())
    }
}

impl Buzzer for EspBuzzer<'_> {
    fn play_tone(&mut self, freq_hz: u32) -> Result<()> {
        self.set_tone(freq_hz)
    }

    fn stop(&mut self) -> Result<()> {
        self.set_tone(0)
    }
}