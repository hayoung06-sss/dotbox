//! 아날로그 조이스틱(ADC1 원샷)과 버튼(GPIO, 내부 풀업, active-low).

use dotbox_core::hal::{InputSource, RawInput};
use dotbox_core::{Error, Result};
use esp_idf_svc::sys;

use super::esp;

/// ADC 최댓값(12비트).
const ADC_MAX: i32 = 4095;
/// 축 하나를 읽을 때 평균 낼 표본 수. 실기기에서 값이 튀어 평균을 낸다(2026-12-10 팀원 확인).
const ADC_SAMPLES: i32 = 4;

pub struct Joystick {
    adc: sys::adc_oneshot_unit_handle_t,
    x: sys::adc_channel_t,
    y: sys::adc_channel_t,
    button: sys::gpio_num_t,
}

/// GPIO 번호를 ADC1 채널로 바꾼다. ADC2는 Wi-Fi와 함께 쓸 수 없어서 거부한다.
fn adc1_channel(gpio: u8) -> Result<sys::adc_channel_t> {
    let mut unit: sys::adc_unit_t = 0;
    let mut channel: sys::adc_channel_t = 0;
    esp(
        unsafe { sys::adc_oneshot_io_to_channel(gpio.into(), &mut unit, &mut channel) },
        "조이스틱 ADC 핀",
    )?;
    if unit != sys::adc_unit_t_ADC_UNIT_1 {
        log::error!("GPIO{gpio}는 ADC1 핀이 아닙니다");
        return Err(Error::InvalidArgument);
    }
    Ok(channel)
}

impl Joystick {
    pub fn new(x_gpio: u8, y_gpio: u8, button_gpio: u8) -> Result<Self> {
        let x = adc1_channel(x_gpio)?;
        let y = adc1_channel(y_gpio)?;

        let mut unit_config: sys::adc_oneshot_unit_init_cfg_t = unsafe { core::mem::zeroed() };
        unit_config.unit_id = sys::adc_unit_t_ADC_UNIT_1;
        let mut adc = core::ptr::null_mut();
        esp(
            unsafe { sys::adc_oneshot_new_unit(&unit_config, &mut adc) },
            "조이스틱 ADC",
        )?;
        let mut channel_config: sys::adc_oneshot_chan_cfg_t = unsafe { core::mem::zeroed() };
        // 0~3.3 V 전 범위를 읽는다.
        channel_config.atten = sys::adc_atten_t_ADC_ATTEN_DB_12;
        channel_config.bitwidth = sys::adc_bitwidth_t_ADC_BITWIDTH_12;
        for channel in [x, y] {
            esp(
                unsafe { sys::adc_oneshot_config_channel(adc, channel, &channel_config) },
                "조이스틱 ADC 채널",
            )?;
        }

        let button = sys::gpio_num_t::from(button_gpio);
        unsafe {
            esp(sys::gpio_reset_pin(button), "버튼 핀")?;
            esp(
                sys::gpio_set_direction(button, sys::gpio_mode_t_GPIO_MODE_INPUT),
                "버튼 핀 방향",
            )?;
            esp(
                sys::gpio_set_pull_mode(button, sys::gpio_pull_mode_t_GPIO_PULLUP_ONLY),
                "버튼 풀업",
            )?;
        }
        let joystick = Self { adc, x, y, button };
        // 전원을 넣은 직후에는 값이 안정되지 않는다. 엔진이 첫 값을 중앙으로 잡기 전에 기다렸다가 버린다.
        std::thread::sleep(std::time::Duration::from_millis(100));
        for channel in [x, y] {
            joystick.read_axis(channel)?;
        }
        Ok(joystick)
    }

    /// 축 값을 읽는다. 채널을 바꾼 직후의 첫 표본은 버리고 나머지를 평균 낸다.
    fn read_axis(&self, channel: sys::adc_channel_t) -> Result<u16> {
        let mut value = 0;
        let _ = unsafe { sys::adc_oneshot_read(self.adc, channel, &mut value) };
        let mut sum = 0;
        for _ in 0..ADC_SAMPLES {
            esp(
                unsafe { sys::adc_oneshot_read(self.adc, channel, &mut value) },
                "조이스틱 읽기",
            )?;
            sum += value.clamp(0, ADC_MAX);
        }
        Ok((sum / ADC_SAMPLES) as u16)
    }
}

impl InputSource for Joystick {
    fn read(&mut self) -> Result<RawInput> {
        Ok(RawInput {
            x: self.read_axis(self.x)?,
            y: self.read_axis(self.y)?,
            button_down: unsafe { sys::gpio_get_level(self.button) } == 0,
        })
    }
}
