use dotbox_core::hal::{InputSource, RawInput};
use dotbox_core::{Error, Result};
use esp_idf_hal::delay::FreeRtos;
use esp_idf_hal::gpio::{AnyIOPin, Input, PinDriver, Pull};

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

        FreeRtos::delay_ms(100);
        for _ in 0..4 {
            let _ = read_adc_avg(adc_handle, joy_x_chan);
            let _ = read_adc_avg(adc_handle, joy_y_chan);
        }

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

    pub fn joy_pins(&self) -> (i32, i32) {
        (self.joy_x_pin, self.joy_y_pin)
    }

    pub fn button_pin(&self) -> i32 {
        self.button_pin
    }

    pub fn dock_sensor_pin(&self) -> i32 {
        self.dock_sensor_pin
    }

    pub fn is_docked(&self) -> bool {
        self.dock_sensor.is_low()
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
        let x = read_adc_avg(self.adc_handle, self.joy_x_chan)?;
        let y = read_adc_avg(self.adc_handle, self.joy_y_chan)?;
        let button_down = self.button.is_low();
        Ok(RawInput { x, y, button_down })
    }
}

fn read_adc_avg(
    adc_handle: esp_idf_sys::adc_oneshot_unit_handle_t,
    channel: esp_idf_sys::adc_channel_t,
) -> Result<u16> {
    let mut raw: std::ffi::c_int = 0;
    let _ = unsafe { esp_idf_sys::adc_oneshot_read(adc_handle, channel, &mut raw) };

    let mut sum: i32 = 0;
    for _ in 0..4 {
        let err = unsafe { esp_idf_sys::adc_oneshot_read(adc_handle, channel, &mut raw) };
        if err != esp_idf_sys::ESP_OK {
            return Err(Error::Io);
        }
        sum += raw.clamp(0, 4095);
    }
    Ok((sum / 4) as u16)
}

fn resolve_adc1_channel(pin: i32) -> Result<esp_idf_sys::adc_channel_t> {
    let mut unit: esp_idf_sys::adc_unit_t = 0;
    let mut channel: esp_idf_sys::adc_channel_t = 0;
    let err = unsafe { esp_idf_sys::adc_oneshot_io_to_channel(pin, &mut unit, &mut channel) };
    if err != esp_idf_sys::ESP_OK || unit != esp_idf_sys::adc_unit_t_ADC_UNIT_1 {
        return Err(Error::InvalidArgument);
    }
    Ok(channel)
}