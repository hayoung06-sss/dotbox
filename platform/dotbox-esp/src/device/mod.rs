//! ESP-IDF 위의 실행기. 보드마다 핀이 달라서 GPIO 번호를 런타임에 받는 ESP-IDF C API를 직접 쓴다.

mod buzzer;
mod display;
mod input;
mod link;
mod status;

use std::convert::Infallible;
use std::thread;
use std::time::Duration;

use dotbox_core::board::{self, Board, Pins};
use dotbox_core::hal::Clock;
use dotbox_core::pairing::{ROLE_RECORD_LEN, RoleRecord};
use dotbox_core::protocol::BuildId;
use dotbox_core::testing::{FakeDisplay, FakeInput, loopback_pair};
use dotbox_core::{Engine, EngineConfig, Error, Games, Io, LinkState, Result, Side};
use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::sys;

use buzzer::LedcBuzzer;
use display::Ws2812;
use input::Joystick;
use link::EspNowLink;
use status::StatusLed;

use crate::Options;

/// 빌드할 때 받은 보드 id. 없으면 기본 보드를 쓴다.
const BOARD_ID: Option<&str> = option_env!("DOTBOX_BOARD");
/// 빌드할 때 받은 칩 이름(`MCU`). 보드의 칩과 맞는지 확인한다.
const MCU: Option<&str> = option_env!("MCU");

/// 역할 레코드 파티션(`docs/cli.md` 5.3). 이름으로 찾는다.
const ROLE_PARTITION_LABEL: &core::ffi::CStr = c"dotbox";

/// 루프 간격. 틱(16 ms)보다 잘게 돌려 입력과 수신을 자주 처리한다.
/// FreeRTOS 틱이 1 ms여야 이 간격이 지켜진다(`sdkconfig.defaults`의 `CONFIG_FREERTOS_HZ=1000`).
const LOOP_INTERVAL: Duration = Duration::from_millis(2);

/// 게임을 실행한다. 반환하지 않는다.
///
/// `make_games`는 게임(또는 [`Games`] 목록)을 만드는 함수다. 복구할 수 없는 오류가 나면 로그를 남기고
/// 재시작한다(`docs/errors.md` 3장).
pub fn run<F, T>(make_games: F) -> !
where
    F: Fn() -> T,
    T: Into<Games>,
{
    run_with(make_games, Options::default())
}

/// [`run`]과 같지만 실행 옵션을 받는다.
pub fn run_with<F, T>(make_games: F, options: Options) -> !
where
    F: Fn() -> T,
    T: Into<Games>,
{
    sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    match start(make_games, options) {
        Ok(never) => match never {},
        Err(err) => restart(err),
    }
}

fn start<F, T>(make_games: F, options: Options) -> Result<Infallible>
where
    F: Fn() -> T,
    T: Into<Games>,
{
    let build_id = build_id();
    log::info!(
        "DotBox 시작: 리셋 원인 {}, build_id {}",
        reset_reason(),
        hex(&build_id)
    );

    let board = selected_board();
    let Some(pins) = board.pins else {
        log::error!(
            "'{}'는 핀맵이 없는 범용 프로필입니다. docs/boards.md에 핀맵을 추가하세요",
            board.id
        );
        park();
    };
    log::info!("보드 {} ({})", board.id, board.name);

    let role = role();
    let mut devices = Devices::new(&pins)?;
    let clock = EspClock;
    let seed = random_seed();
    let config = EngineConfig {
        seed,
        ..EngineConfig::new(role, build_id)
    };
    let mut engine = Engine::new(make_games(), config, clock.now_ms())?;
    log::info!("역할 {role:?}, 연결 상태 {:?}", engine.link_state());

    if options.solo {
        let partner_config = EngineConfig {
            seed,
            ..EngineConfig::new(
                match role {
                    Side::Left => Side::Right,
                    Side::Right => Side::Left,
                },
                build_id,
            )
        };
        let partner = Engine::new(make_games(), partner_config, clock.now_ms())?;
        return run_solo(engine, partner, devices, &clock);
    }

    let peripherals = Peripherals::take().map_err(io("주변장치"))?;
    let sysloop = EspSystemEventLoop::take().map_err(io("이벤트 루프"))?;
    let nvs = EspDefaultNvsPartition::take().map_err(io("NVS"))?;
    let mut link = EspNowLink::new(peripherals.modem, sysloop, nvs)?;
    let mut last_state = engine.link_state();

    loop {
        let now = clock.now_ms();
        let mut io = Io {
            display: &mut devices.display,
            input: &mut devices.input,
            link: &mut link,
            buzzer: Some(&mut devices.buzzer),
        };
        engine.step(now, &mut io)?;

        devices.show_link_state(engine.link_state(), &mut last_state, now)?;
        thread::sleep(LOOP_INTERVAL);
    }
}

/// 혼자 실행: 상대 모듈의 엔진을 같은 칩에서 함께 돌린다(`docs/boards.md` 7장).
///
/// 상대는 화면이 없고 조이스틱은 중앙에 둔다. 부저는 왼쪽(마스터) 엔진이 쓴다. ESP-NOW를 켜지 않고
/// 메모리 안의 링크로 잇는다. 이 링크는 송신마다 할당하므로 개발·시험용이다.
fn run_solo(
    mut engine: Engine,
    mut partner: Engine,
    mut devices: Devices,
    clock: &EspClock,
) -> Result<Infallible> {
    log::warn!("혼자 실행 모드: 상대 모듈 없이 이 칩에서 두 엔진을 돌립니다");
    let (mut link, mut partner_link, _switch) = loopback_pair();
    let mut partner_display = FakeDisplay::default();
    let mut partner_input = FakeInput::default();
    let local_is_master = engine.role() == Side::Left;
    let mut last_state = engine.link_state();

    loop {
        let now = clock.now_ms();
        let mut io = Io {
            display: &mut devices.display,
            input: &mut devices.input,
            link: &mut link,
            buzzer: if local_is_master {
                Some(&mut devices.buzzer)
            } else {
                None
            },
        };
        engine.step(now, &mut io)?;
        let mut partner_io = Io {
            display: &mut partner_display,
            input: &mut partner_input,
            link: &mut partner_link,
            buzzer: if local_is_master {
                None
            } else {
                Some(&mut devices.buzzer)
            },
        };
        partner.step(now, &mut partner_io)?;

        devices.show_link_state(engine.link_state(), &mut last_state, now)?;
        thread::sleep(LOOP_INTERVAL);
    }
}

/// 한 모듈의 장치.
struct Devices {
    display: Ws2812,
    input: Joystick,
    buzzer: LedcBuzzer,
    status: Option<StatusLed>,
}

impl Devices {
    fn new(pins: &Pins) -> Result<Self> {
        Ok(Self {
            display: Ws2812::new(pins.led_data)?,
            input: Joystick::new(pins.joystick_x, pins.joystick_y, pins.button)?,
            buzzer: LedcBuzzer::new(pins.buzzer)?,
            status: pins.status_led.map(StatusLed::new).transpose()?,
        })
    }

    /// 연결 상태가 바뀌면 로그를 남기고 상태 LED를 갱신한다.
    fn show_link_state(&mut self, state: LinkState, last: &mut LinkState, now: u32) -> Result<()> {
        if state != *last {
            log::info!("연결 상태: {last:?} -> {state:?}");
            *last = state;
        }
        if let Some(led) = self.status.as_mut() {
            led.set(state.status_led_on(now))?;
        }
        Ok(())
    }
}

/// `esp_timer` 기반 밀리초 시계.
struct EspClock;

impl Clock for EspClock {
    fn now_ms(&self) -> u32 {
        // 마이크로초 i64를 밀리초 u32로 자른다. 엔진은 u32 순환을 처리한다.
        (unsafe { sys::esp_timer_get_time() } / 1000) as u32
    }
}

fn selected_board() -> &'static Board {
    let board = match BOARD_ID {
        Some(id) => board::find(id).unwrap_or_else(|| {
            log::error!("알 수 없는 보드 '{id}'. 기본 보드로 동작합니다");
            board::default_board()
        }),
        None => board::default_board(),
    };
    if let Some(mcu) = MCU
        && mcu != board.chip.mcu()
    {
        log::error!(
            "보드 '{}'의 칩은 {}인데 {mcu}용으로 빌드했습니다",
            board.id,
            board.chip.mcu()
        );
        park();
    }
    board
}

/// 역할 레코드를 읽는다. 없거나 깨졌으면 왼쪽(마스터)으로 동작한다.
/// 역할 선택 화면(`docs/pairing.md` 2.2)은 아직 없다.
fn role() -> Side {
    match read_role_record() {
        Ok(record) => record.side,
        Err(err) => {
            log::warn!(
                "역할 레코드를 읽지 못했습니다({err}). `dotbox flash --side`로 구우세요. 왼쪽(마스터)으로 동작합니다"
            );
            Side::Left
        }
    }
}

fn read_role_record() -> Result<RoleRecord> {
    let partition = unsafe {
        sys::esp_partition_find_first(
            sys::esp_partition_type_t_ESP_PARTITION_TYPE_DATA,
            sys::esp_partition_subtype_t_ESP_PARTITION_SUBTYPE_ANY,
            ROLE_PARTITION_LABEL.as_ptr(),
        )
    };
    if partition.is_null() {
        return Err(Error::Unsupported);
    }
    let mut bytes = [0u8; ROLE_RECORD_LEN];
    esp(
        unsafe { sys::esp_partition_read(partition, 0, bytes.as_mut_ptr().cast(), bytes.len()) },
        "역할 레코드 읽기",
    )?;
    RoleRecord::from_bytes(&bytes)
}

/// 앱 설명자의 ELF SHA-256 앞 8바이트(`docs/pairing.md` 3.1).
fn build_id() -> BuildId {
    let description = unsafe { &*sys::esp_app_get_description() };
    let mut id = [0; 8];
    id.copy_from_slice(&description.app_elf_sha256[..8]);
    id
}

fn random_seed() -> u64 {
    let (high, low) = unsafe { (sys::esp_random(), sys::esp_random()) };
    (u64::from(high) << 32) | u64::from(low)
}

fn reset_reason() -> &'static str {
    #[allow(non_upper_case_globals)]
    match unsafe { sys::esp_reset_reason() } {
        sys::esp_reset_reason_t_ESP_RST_POWERON => "전원",
        sys::esp_reset_reason_t_ESP_RST_SW => "소프트웨어 재시작",
        sys::esp_reset_reason_t_ESP_RST_PANIC => "panic",
        sys::esp_reset_reason_t_ESP_RST_INT_WDT
        | sys::esp_reset_reason_t_ESP_RST_TASK_WDT
        | sys::esp_reset_reason_t_ESP_RST_WDT => "워치독",
        sys::esp_reset_reason_t_ESP_RST_BROWNOUT => "전압 강하",
        sys::esp_reset_reason_t_ESP_RST_EXT => "외부 리셋",
        _ => "기타",
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// 복구할 수 없는 오류. 로그를 남기고 재시작한다(`docs/errors.md` 3.1).
fn restart(err: Error) -> ! {
    log::error!("복구할 수 없는 오류: {err}. 재시작합니다");
    // 로그가 시리얼로 나갈 시간을 준다.
    thread::sleep(Duration::from_millis(100));
    unsafe { sys::esp_restart() }
}

/// 재시작해도 해결되지 않는 설정 문제. 재시작을 반복하지 않고 멈춰 있는다.
fn park() -> ! {
    loop {
        thread::sleep(Duration::from_secs(1));
    }
}

/// ESP-IDF 오류 코드를 엔진 오류로 바꾼다. 원인은 로그로 남긴다.
fn esp(code: sys::esp_err_t, what: &str) -> Result<()> {
    sys::EspError::convert(code).map_err(io(what))
}

fn io(what: &str) -> impl FnOnce(sys::EspError) -> Error + '_ {
    move |err| {
        log::error!("{what}: {err}");
        Error::Io
    }
}
