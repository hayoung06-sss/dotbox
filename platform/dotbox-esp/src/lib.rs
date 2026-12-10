//! ESP32 DotBox runtime (`dotbox-esp`).

pub mod board;
pub mod drivers;

use dotbox_core::hal::{Clock, Display};
use dotbox_core::protocol::BuildId;
use dotbox_core::testing::{FakeDisplay, FakeInput, loopback_pair};
use dotbox_core::{DEFAULT_BRIGHTNESS_PERCENT, Engine, EngineConfig, Error, Io, LinkState, Side};
use esp_idf_hal::delay::FreeRtos;
use esp_idf_hal::gpio::PinDriver;
use esp_idf_hal::peripherals::Peripherals;
use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::nvs::EspDefaultNvsPartition;

pub use board::PinMap;
pub use dotbox_core::{Games, Result};

use crate::board::PinPool;
use crate::drivers::{EspBuzzer, EspClock, EspDisplay, EspInput, EspLink};

const STEP_INTERVAL_MS: u32 = 2;

/// ESP32 runtime configuration (pin map, wiring, brightness, solo test mode).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EspConfig {
    pub pins: PinMap,
    pub serpentine: bool,
    pub brightness_percent: u8,
    /// When true, attaches an internal virtual partner module so a single ESP32 board
    /// immediately enters `Connected` state for standalone hardware testing.
    pub solo_mode: bool,
}

impl Default for EspConfig {
    fn default() -> Self {
        Self {
            pins: PinMap::default(),
            serpentine: false,
            brightness_percent: DEFAULT_BRIGHTNESS_PERCENT,
            solo_mode: false,
        }
    }
}

impl EspConfig {
    pub const fn with_pins(mut self, pins: PinMap) -> Self {
        self.pins = pins;
        self
    }

    pub const fn with_serpentine(mut self, serpentine: bool) -> Self {
        self.serpentine = serpentine;
        self
    }

    pub const fn with_brightness_percent(mut self, percent: u8) -> Self {
        self.brightness_percent = percent;
        self
    }

    pub const fn with_solo_mode(mut self, solo_mode: bool) -> Self {
        self.solo_mode = solo_mode;
        self
    }
}

pub fn board_name() -> &'static str {
    board::BOARD_NAME
}

fn read_build_id() -> BuildId {
    let mut id = [0u8; 8];
    let desc = unsafe { esp_idf_sys::esp_app_get_description() };
    if !desc.is_null() {
        let sha = unsafe { &(*desc).app_elf_sha256 };
        id.copy_from_slice(&sha[..8]);
    }
    id
}

fn hardware_seed() -> u64 {
    let hi = u64::from(unsafe { esp_idf_sys::esp_random() });
    let lo = u64::from(unsafe { esp_idf_sys::esp_random() });
    let seed = (hi << 32) | lo;
    if seed == 0 { 1 } else { seed }
}

fn status_led_on(state: LinkState, now_ms: u32) -> bool {
    match state {
        LinkState::Connected => true,
        LinkState::Searching => (now_ms % 1000) < 500,
        LinkState::Rejected(_) => (now_ms % 250) < 125,
    }
}

pub fn run<F, T>(make_games: F) -> !
where
    F: Fn() -> T,
    T: Into<Games>,
{
    run_with_config(make_games, EspConfig::default())
}

pub fn run_with_config<F, T>(make_games: F, esp_config: EspConfig) -> !
where
    F: Fn() -> T,
    T: Into<Games>,
{
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    if let Err(err) = run_inner(make_games, esp_config) {
        eprintln!("[dotbox-esp] fatal error: {err}. restarting in 1s...");
        FreeRtos::delay_ms(1000);
        unsafe { esp_idf_sys::esp_restart() };
    }

    unreachable!("engine loop never exits normally")
}

fn run_inner<F, T>(make_games: F, esp_config: EspConfig) -> Result<()>
where
    F: Fn() -> T,
    T: Into<Games>,
{
    let pins = esp_config.pins;
    pins.validate()?;

    let reset_reason = unsafe { esp_idf_sys::esp_reset_reason() };
    let build_id = read_build_id();
    let role = match drivers::storage::read_role_record() {
        Some(record) => {
            println!("[dotbox-esp] role record loaded: {:?}", record.side);
            record.side
        }
        None => {
            eprintln!("[dotbox-esp] warn: no role record in dotbox partition, defaulting to Left");
            Side::Left
        }
    };

    println!(
        "[dotbox-esp] boot: board={}, role={:?}, solo={}, reset_reason={}, build_id={:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        board_name(),
        role,
        esp_config.solo_mode,
        reset_reason,
        build_id[0],
        build_id[1],
        build_id[2],
        build_id[3],
        build_id[4],
        build_id[5],
        build_id[6],
        build_id[7],
    );
    println!(
        "[dotbox-esp] pins: led={}, joy=({}, {}), btn={}, buzzer={}, dock={}, status_led={}",
        pins.led_data,
        pins.joy_x,
        pins.joy_y,
        pins.joy_button,
        pins.buzzer,
        pins.dock_sensor,
        pins.status_led,
    );

    let peripherals = Peripherals::take().map_err(|_| Error::Io)?;
    let mut pin_pool = PinPool::new(peripherals.pins);
    pin_pool.reserve_if_present(pins.joy_x);
    pin_pool.reserve_if_present(pins.joy_y);

    let led_pin = pin_pool.take_io(pins.led_data)?;
    let button_pin = pin_pool.take_io(pins.joy_button)?;
    let buzzer_pin = pin_pool.take_io(pins.buzzer)?;
    let dock_pin = pin_pool.take_io(pins.dock_sensor)?;
    let status_led_pin = pin_pool.take_io(pins.status_led)?;

    let mut display = EspDisplay::new(peripherals.rmt.channel0, led_pin, pins.led_data)?;
    display.set_serpentine(esp_config.serpentine);
    display.set_brightness_percent(esp_config.brightness_percent)?;

    let mut input = EspInput::new(
        pins.joy_x,
        pins.joy_y,
        button_pin,
        pins.joy_button,
        dock_pin,
        pins.dock_sensor,
    )?;
    let mut buzzer = EspBuzzer::new(
        peripherals.ledc.timer0,
        peripherals.ledc.channel0,
        buzzer_pin,
        pins.buzzer,
    )?;
    let mut status_led = PinDriver::output(status_led_pin).map_err(|_| Error::Io)?;
    let clock = EspClock::new();
    let seed = hardware_seed();

    let config = EngineConfig {
        seed,
        brightness_percent: esp_config.brightness_percent,
        ..EngineConfig::new(role, build_id)
    };
    let mut engine = Engine::new(make_games(), config, clock.now_ms())?;
    let mut last_link_state = engine.link_state();

    if esp_config.solo_mode {
        let (left_link, right_link, _switch) = loopback_pair();
        let (partner_role, mut my_link, mut partner_link) = match role {
            Side::Left => (Side::Right, left_link, right_link),
            Side::Right => (Side::Left, right_link, left_link),
        };
        let partner_config = EngineConfig {
            seed,
            brightness_percent: esp_config.brightness_percent,
            ..EngineConfig::new(partner_role, build_id)
        };
        let mut partner_engine = Engine::new(make_games(), partner_config, clock.now_ms())?;
        let mut partner_display = FakeDisplay::default();
        let mut partner_input = FakeInput::default();

        loop {
            let now_ms = clock.now_ms();
            if role == Side::Left {
                let mut partner_io = Io {
                    display: &mut partner_display,
                    input: &mut partner_input,
                    link: &mut partner_link,
                    buzzer: None,
                };
                partner_engine.step(now_ms, &mut partner_io)?;

                let mut io = Io {
                    display: &mut display,
                    input: &mut input,
                    link: &mut my_link,
                    buzzer: Some(&mut buzzer),
                };
                engine.step(now_ms, &mut io)?;
            } else {
                // Master(Left) drives game sound, so attach real buzzer to virtual master in solo Right mode.
                let mut partner_io = Io {
                    display: &mut partner_display,
                    input: &mut partner_input,
                    link: &mut partner_link,
                    buzzer: Some(&mut buzzer),
                };
                partner_engine.step(now_ms, &mut partner_io)?;

                let mut io = Io {
                    display: &mut display,
                    input: &mut input,
                    link: &mut my_link,
                    buzzer: None,
                };
                engine.step(now_ms, &mut io)?;
            }

            let current_link_state = engine.link_state();
            if current_link_state != last_link_state {
                println!("[dotbox-esp] link state: {last_link_state:?} -> {current_link_state:?}");
                last_link_state = current_link_state;
            }
            if status_led_on(current_link_state, now_ms) {
                let _ = status_led.set_high();
            } else {
                let _ = status_led.set_low();
            }
            FreeRtos::delay_ms(STEP_INTERVAL_MS);
        }
    } else {
        let sysloop = EspSystemEventLoop::take().map_err(|_| Error::Io)?;
        let nvs = EspDefaultNvsPartition::take().map_err(|_| Error::Io)?;
        let mut link = EspLink::new(peripherals.modem, sysloop, nvs)?;

        loop {
            let now_ms = clock.now_ms();
            let mut io = Io {
                display: &mut display,
                input: &mut input,
                link: &mut link,
                buzzer: Some(&mut buzzer),
            };
            engine.step(now_ms, &mut io)?;

            let current_link_state = engine.link_state();
            if current_link_state != last_link_state {
                println!("[dotbox-esp] link state: {last_link_state:?} -> {current_link_state:?}");
                last_link_state = current_link_state;
            }
            if status_led_on(current_link_state, now_ms) {
                let _ = status_led.set_high();
            } else {
                let _ = status_led.set_low();
            }
            FreeRtos::delay_ms(STEP_INTERVAL_MS);
        }
    }
}