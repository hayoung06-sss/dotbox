//! 조이스틱(ADC1 X/Y), 버튼, 결합 감지 홀센서 드라이버 (`dotbox_core::hal::InputSource` 구현).

use dotbox_core::hal::{InputSource, RawInput};
use dotbox_core::{Error, Result};
use esp_idf_hal::adc::attenuation::DB_11;
use esp_idf_hal::adc::oneshot::config::AdcChannelConfig;
use esp_idf_hal::adc::oneshot::{AdcChannelDriver, AdcDriver};
use esp_idf_hal::adc::ADC1;
use esp_idf_hal::gpio::{ADCPin, AnyInputPin, Input, InputPin, OutputPin, PinDriver, Pull};
use esp_idf_hal::peripheral::Peripheral;

use crate::board::{PIN_DOCK_SENSOR, PIN_JOY_BUTTON, PIN_JOY_X, PIN_JOY_Y};

/// ESP32 ADC1 + GPIO 입력 드라이버.
pub struct EspInput<'d, X, Y>
where
    X: ADCPin<Adc = ADC1>,
    Y: ADCPin<Adc = ADC1>,
{
    joy_x: AdcChannelDriver<'d, X, &'d AdcDriver<'d, ADC1>>,
    joy_y: AdcChannelDriver<'d, Y, &'d AdcDriver<'d, ADC1>>,
    button: PinDriver<'d, AnyInputPin, Input>,
    dock_sensor: PinDriver<'d, AnyInputPin, Input>,
}

impl<'d, X, Y> EspInput<'d, X, Y>
where
    X: ADCPin<Adc = ADC1>,
    Y: ADCPin<Adc = ADC1>,
{
    /// ADC1 드라이버와 보드 핀으로 조이스틱·버튼·홀센서 입력을 초기화한다.
    pub fn new<B, D>(
        adc1: &'d AdcDriver<'d, ADC1>,
        joy_x_pin: impl Peripheral<P = X> + 'd,
        joy_y_pin: impl Peripheral<P = Y> + 'd,
        button_pin: B,
        dock_sensor_pin: D,
    ) -> Result<Self>
    where
        B: InputPin + OutputPin + 'd,
        D: InputPin + OutputPin + 'd,
    {
        let cfg = AdcChannelConfig {
            attenuation: DB_11,
            ..Default::default()
        };
        let joy_x = AdcChannelDriver::new(adc1, joy_x_pin, &cfg).map_err(|_| Error::Io)?;
        let joy_y = AdcChannelDriver::new(adc1, joy_y_pin, &cfg).map_err(|_| Error::Io)?;

        let mut button = PinDriver::input(button_pin.downgrade_input()).map_err(|_| Error::Io)?;
        button.set_pull(Pull::Up).map_err(|_| Error::Io)?;

        let mut dock_sensor =
            PinDriver::input(dock_sensor_pin.downgrade_input()).map_err(|_| Error::Io)?;
        dock_sensor.set_pull(Pull::Up).map_err(|_| Error::Io)?;

        Ok(Self {
            joy_x,
            joy_y,
            button,
            dock_sensor,
        })
    }

    /// 조이스틱 X/Y 핀 번호를 돌려준다.
    pub fn joy_pins(&self) -> (i32, i32) {
        (PIN_JOY_X, PIN_JOY_Y)
    }

    /// 조이스틱 버튼 핀 번호를 돌려준다.
    pub fn button_pin(&self) -> i32 {
        PIN_JOY_BUTTON
    }

    /// 결합 감지 홀센서 핀 번호를 돌려준다.
    pub fn dock_sensor_pin(&self) -> i32 {
        PIN_DOCK_SENSOR
    }

    /// 홀센서로 결합 여부(active-low)를 읽는다.
    pub fn is_docked(&self) -> bool {
        self.dock_sensor.is_low()
    }
}

impl<X, Y> InputSource for EspInput<'_, X, Y>
where
    X: ADCPin<Adc = ADC1>,
    Y: ADCPin<Adc = ADC1>,
{
    fn read(&mut self) -> Result<RawInput> {
        let x = self.joy_x.read_raw().map_err(|_| Error::Io)?;
        let y = self.joy_y.read_raw().map_err(|_| Error::Io)?;
        let button_down = self.button.is_low();
        Ok(RawInput { x, y, button_down })
    }
}