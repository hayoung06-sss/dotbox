//! 조이스틱(ADC1 X/Y), 버튼, 결합 감지 홀센서 드라이버 (`dotbox_core::hal::InputSource` 구현).

use dotbox_core::hal::{InputSource, RawInput};
use dotbox_core::{Error, Result};
use esp_idf_hal::gpio::{AnyIOPin, Input, PinDriver, Pull};

/// ESP32 ADC1(가변 핀 지원) + GPIO 입력 드라이버.
pub struct EspInput<'d> {
    adc_handle: esp_idf_sys::adc_oneshot_unit_handle_t,
    joy_x_chan: esp_idf_sys::adc_channel_t,
    joy_y_chan: esp_idf_sys::adc_channel_t,
    joy_x_pin: i32,
    joy_y_pin: i32,
    button: PinDriver<'d, AnyIOPin, Input>,
    button_pin: i32,
    dock_sensor: PinDriver<'d, AnyIOPin, Input>,
    dock_sensor_pin: i32,
}

impl<'d> EspInput<'d> {
    /// 지정한 ADC1 조이스틱 핀 번호와 버튼·홀센서 핀으로 입력 드라이버를 초기화한다.
    ///
    /// `joy_x_pin`, `joy_y_pin`이 ADC1 핀이 아니면 [`Error::InvalidArgument`]를 돌려준다.
    pub fn new(
        joy_x_pin: i32,
        joy_y_pin: i32,
        button_pin: AnyIOPin,
        button_pin_num: i32,
        dock_sensor_pin: AnyIOPin,
        dock_sensor_pin_num: i32,
    ) -> Result<Self> {
        let joy_x_chan = resolve_adc1_channel(joy_x_pin)?;
        let joy_y_chan = resolve_adc1_channel(joy_y_pin)?;

        let mut init_cfg = esp_idf_sys::adc_oneshot_unit_init_cfg_t::default();
        init_cfg.unit_id = esp_idf_sys::adc_unit_t_ADC_UNIT_1;

        let mut adc_handle: esp_idf_sys::adc_oneshot_unit_handle_t = std::ptr::null_mut();
        let err = unsafe { esp_idf_sys::adc_oneshot_new_unit(&init_cfg, &mut adc_handle) };
        if err != esp_idf_sys::ESP_OK || adc_handle.is_null() {
            return Err(Error::Io);
        }

        let mut chan_cfg = esp_idf_sys::adc_oneshot_chan_cfg_t::default();
        chan_cfg.bitwidth = esp_idf_sys::adc_bitwidth_t_ADC_BITWIDTH_DEFAULT;
        chan_cfg.atten = esp_idf_sys::adc_atten_t_ADC_ATTEN_DB_12;

        let cfg_x =
            unsafe { esp_idf_sys::adc_oneshot_config_channel(adc_handle, joy_x_chan, &chan_cfg) };
        let cfg_y =
            unsafe { esp_idf_sys::adc_oneshot_config_channel(adc_handle, joy_y_chan, &chan_cfg) };
        if cfg_x != esp_idf_sys::ESP_OK || cfg_y != esp_idf_sys::ESP_OK {
            unsafe {
                let _ = esp_idf_sys::adc_oneshot_del_unit(adc_handle);
            }
            return Err(Error::Io);
        }

        let mut button = PinDriver::input(button_pin).map_err(|_| Error::Io)?;
        button.set_pull(Pull::Up).map_err(|_| Error::Io)?;

        let mut dock_sensor = PinDriver::input(dock_sensor_pin).map_err(|_| Error::Io)?;
        dock_sensor.set_pull(Pull::Up).map_err(|_| Error::Io)?;

        Ok(Self {
            adc_handle,
            joy_x_chan,
            joy_y_chan,
            joy_x_pin,
            joy_y_pin,
            button,
            button_pin: button_pin_num,
            dock_sensor,
            dock_sensor_pin: dock_sensor_pin_num,
        })
    }

    /// 조이스틱 X/Y 핀 번호를 돌려준다.
    pub fn joy_pins(&self) -> (i32, i32) {
        (self.joy_x_pin, self.joy_y_pin)
    }

    /// 조이스틱 버튼 핀 번호를 돌려준다.
    pub fn button_pin(&self) -> i32 {
        self.button_pin
    }

    /// 결합 감지 홀센서 핀 번호를 돌려준다.
    pub fn dock_sensor_pin(&self) -> i32 {
        self.dock_sensor_pin
    }

    /// 홀센서로 결합 여부(active-low)를 읽는다.
    pub fn is_docked(&self) -> bool {
        self.dock_sensor.is_low()
    }

    fn read_adc(&self, channel: esp_idf_sys::adc_channel_t) -> Result<u16> {
        let mut raw: std::ffi::c_int = 0;
        let err = unsafe { esp_idf_sys::adc_oneshot_read(self.adc_handle, channel, &mut raw) };
        if err != esp_idf_sys::ESP_OK {
            return Err(Error::Io);
        }
        Ok(raw.clamp(0, 4095) as u16)
    }
}

impl Drop for EspInput<'_> {
    fn drop(&mut self) {
        if !self.adc_handle.is_null() {
            unsafe {
                let _ = esp_idf_sys::adc_oneshot_del_unit(self.adc_handle);
            }
        }
    }
}

impl InputSource for EspInput<'_> {
    fn read(&mut self) -> Result<RawInput> {
        let x = self.read_adc(self.joy_x_chan)?;
        let y = self.read_adc(self.joy_y_chan)?;
        let button_down = self.button.is_low();
        Ok(RawInput { x, y, button_down })
    }
}

/// GPIO 번호를 ADC1 채널로 변환한다. ADC2이거나 아날로그 미지원 핀이면 거부한다.
fn resolve_adc1_channel(pin: i32) -> Result<esp_idf_sys::adc_channel_t> {
    let mut unit: esp_idf_sys::adc_unit_t = 0;
    let mut channel: esp_idf_sys::adc_channel_t = 0;
    let err = unsafe { esp_idf_sys::adc_oneshot_io_to_channel(pin, &mut unit, &mut channel) };
    if err != esp_idf_sys::ESP_OK || unit != esp_idf_sys::adc_unit_t_ADC_UNIT_1 {
        return Err(Error::InvalidArgument);
    }
    Ok(channel)
}