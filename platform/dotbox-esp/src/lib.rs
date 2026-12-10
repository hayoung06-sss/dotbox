//! ESP32 실기기용 DotBox 실행기 (`dotbox-esp`).

pub mod board;
pub mod drivers;

use dotbox_core::hal::{Clock, Display};
use dotbox_core::protocol::BuildId;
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

/// 루프 간격(ms). 틱(16ms/33ms)보다 잘게 돌리며 FreeRTOS 워치독에 CPU를 양보한다.
const STEP_INTERVAL_MS: u32 = 2;

/// ESP32 실기기 실행 설정(핀맵·배선·밝기).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EspConfig {
    /// 기능별 GPIO 핀맵. 기본값은 선택된 보드의 표준 핀맵이다.
    pub pins: PinMap,
    /// WS2812B 16×16 매트릭스 지그재그(serpentine) 배선 여부.
    pub serpentine: bool,
    /// 기본 밝기(%). 전원 보호를 위해 최대 25%로 제한된다.
    pub brightness_percent: u8,
}

impl Default for EspConfig {
    fn default() -> Self {
        Self {
            pins: PinMap::default(),
            serpentine: false,
            brightness_percent: DEFAULT_BRIGHTNESS_PERCENT,
        }
    }
}

impl EspConfig {
    /// 핀맵을 교체한다.
    pub const fn with_pins(mut self, pins: PinMap) -> Self {
        self.pins = pins;
        self
    }

    /// 지그재그(serpentine) 배선 여부를 설정한다.
    pub const fn with_serpentine(mut self, serpentine: bool) -> Self {
        self.serpentine = serpentine;
        self
    }

    /// 기본 밝기(%)를 설정한다(최대 25%로 제한됨).
    pub const fn with_brightness_percent(mut self, percent: u8) -> Self {
        self.brightness_percent = percent;
        self
    }
}

/// 선택된 타겟 보드 이름을 돌려준다.
pub fn board_name() -> &'static str {
    board::BOARD_NAME
}

/// ESP-IDF 앱 설명자에서 ELF SHA-256 앞 8바이트를 빌드 식별자로 읽는다.
fn read_build_id() -> BuildId {
    let mut id = [0u8; 8];
    let desc = unsafe { esp_idf_sys::esp_app_get_description() };
    if !desc.is_null() {
        let sha = unsafe { &(*desc).app_elf_sha256 };
        id.copy_from_slice(&sha[..8]);
    }
    id
}

/// 하드웨어 RNG로 64비트 게임 난수 시드를 만든다.
fn hardware_seed() -> u64 {
    let hi = u64::from(unsafe { esp_idf_sys::esp_random() });
    let lo = u64::from(unsafe { esp_idf_sys::esp_random() });
    let seed = (hi << 32) | lo;
    if seed == 0 { 1 } else { seed }
}

/// 연결 상태에 따른 상태 LED 점등 여부를 계산한다(`docs/pairing.md` 4.2).
/// - `Searching`: 1 Hz 깜박임 (500ms 켜짐 / 500ms 꺼짐)
/// - `Connected`: 계속 켜짐
/// - `Rejected`: 4 Hz 빠른 깜박임 (125ms 켜짐 / 125ms 꺼짐)
fn status_led_on(state: LinkState, now_ms: u32) -> bool {
    match state {
        LinkState::Connected => true,
        LinkState::Searching => (now_ms % 1000) < 500,
        LinkState::Rejected(_) => (now_ms % 250) < 125,
    }
}

/// 선택된 보드의 기본 핀맵으로 ESP32 실기기에서 DotBox 게임 엔진을 실행한다.
///
/// 복구할 수 없는 오류가 발생하면 시리얼 로그를 남기고 기기를 재시작하므로 반환하지 않는다(`docs/errors.md`).
pub fn run<F, T>(make_games: F) -> !
where
    F: FnOnce() -> T,
    T: Into<Games>,
{
    run_with_config(make_games, EspConfig::default())
}

/// 사용자 지정 핀맵·배선·밝기 설정([`EspConfig`])으로 ESP32 실기기에서 게임 엔진을 실행한다.
pub fn run_with_config<F, T>(make_games: F, esp_config: EspConfig) -> !
where
    F: FnOnce() -> T,
    T: Into<Games>,
{
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    if let Err(err) = run_inner(make_games, esp_config) {
        eprintln!("[dotbox-esp] 복구 불가 오류: {err}. 1초 뒤 재시작합니다.");
        FreeRtos::delay_ms(1000);
        unsafe { esp_idf_sys::esp_restart() };
    }

    unreachable!("엔진 루프는 정상 종료하지 않는다")
}

fn run_inner<F, T>(make_games: F, esp_config: EspConfig) -> Result<()>
where
    F: FnOnce() -> T,
    T: Into<Games>,
{
    let pins = esp_config.pins;
    pins.validate()?;

    let reset_reason = unsafe { esp_idf_sys::esp_reset_reason() };
    let build_id = read_build_id();
    let role = match drivers::storage::read_role_record() {
        Some(record) => {
            println!("[dotbox-esp] 역할 레코드 로드 완료: {:?}", record.side);
            record.side
        }
        None => {
            eprintln!(
                "[dotbox-esp] 경고: dotbox 파티션에 역할 레코드가 없습니다. 기본값(Left/마스터)으로 실행합니다."
            );
            Side::Left
        }
    };

    println!(
        "[dotbox-esp] 부팅: board={}, role={:?}, reset_reason={}, build_id={:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        board_name(),
        role,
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
        "[dotbox-esp] 핀맵: led={}, joy=({}, {}), btn={}, buzzer={}, dock={}, status_led={}",
        pins.led_data,
        pins.joy_x,
        pins.joy_y,
        pins.joy_button,
        pins.buzzer,
        pins.dock_sensor,
        pins.status_led,
    );

    let peripherals = Peripherals::take().map_err(|_| Error::Io)?;
    let sysloop = EspSystemEventLoop::take().map_err(|_| Error::Io)?;
    let nvs = EspDefaultNvsPartition::take().map_err(|_| Error::Io)?;

    let mut pin_pool = PinPool::new(peripherals.pins);
    // ADC1 핀은 입출력 풀에서 먼저 점유 표시해 중복 할당을 방지한다.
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
    let mut link = EspLink::new(peripherals.modem, sysloop, nvs)?;
    let clock = EspClock::new();

    let config = EngineConfig {
        seed: hardware_seed(),
        brightness_percent: esp_config.brightness_percent,
        ..EngineConfig::new(role, build_id)
    };
    let mut engine = Engine::new(make_games(), config, clock.now_ms())?;
    let mut last_link_state = engine.link_state();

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
            println!("[dotbox-esp] 링크 상태 변경: {last_link_state:?} -> {current_link_state:?}");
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