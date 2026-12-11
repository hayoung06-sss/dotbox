# 보드 프로필 명세 (v0.1)

> 상태: **구현됨**(`dotbox_core::board`, `dotbox build --board`, `dotbox flash --board`, `dotbox-esp`).
> `esp32-devkitc-v4`와 `esp32c3-super-mini`로 펌웨어 빌드까지 확인했다(2026-12-09). 실기기 동작은 확인 전이다.

## 1. 목적

DotBox의 하드웨어 기준은 원본 ESP32 보드(ESP32-DevKitC V4)다("DotBox 게임기 스펙" 탭). 그래도 팀원이 가진 다른 ESP 보드로
펌웨어를 빌드하거나 시험해 볼 수 있도록, 보드마다 칩·Rust 타겟·플래시 크기·핀맵을 한 곳에 모아 둔다.

- 보드 목록은 `dotbox-core`의 `board::BOARDS` 하나뿐이다. 호스트 도구와 펌웨어가 같은 목록을 쓴다.
- 게임 코드는 보드를 모른다. 핀은 플랫폼 실행기(`dotbox-esp`)만 쓴다.

## 2. 흐름

1. `dotbox build`(또는 `flash`)에서 보드를 고른다. `--board`, `dotbox.toml`의 `board`(`dotbox new --board`가 적는다),
   대화형 선택 순으로 정하고 기본은 `esp32-devkitc-v4`다([cli.md](cli.md) 5.1, 6.4).
2. CLI는 `firmware/`에서 `cargo build --target <보드의 Rust 타겟>`을 실행하고 환경 변수 두 개를 넘긴다.
   - `MCU`: ESP-IDF 칩 이름(`esp32`, `esp32c3` 등). `esp-idf-sys`가 읽는다.
   - `DOTBOX_BOARD`: 보드 id(`board::BOARD_ENV`).
3. `dotbox-esp`는 컴파일할 때 `DOTBOX_BOARD`와 `MCU`를 `option_env!`로 읽어 두고, 시작할 때 `board::find`로 핀맵을 찾는다.
   값이 바뀌면 Cargo가 `dotbox-esp`를 다시 컴파일한다.
   - 값이 없으면 기본 보드, 모르는 id면 오류 로그를 남기고 기본 보드로 동작한다.
   - 보드의 칩과 `MCU`가 다르거나 핀맵이 없는 범용 보드면 오류 로그를 남기고 멈춘다. 재시작해도 해결되지 않는 설정 문제라
     재시작을 반복하지 않는다([errors.md](errors.md) 2장).

`firmware/.cargo/config.toml`의 `[env]`에도 기본 보드의 `MCU`, `DOTBOX_BOARD`가 있다. Cargo `[env]`는 이미 설정된 환경 변수를
덮어쓰지 않으므로 CLI가 넘긴 값이 우선한다. CLI 없이 `cargo build`를 직접 실행하면 기본 보드로 빌드된다.

## 3. 보드 목록

| id | 이름 | 칩 | Rust 타겟 | 플래시 | 핀맵 |
|---|---|---|---|---|---|
| `esp32-devkitc-v4` (기본) | ESP32-DevKitC V4 (WROOM-32D) | `esp32` | `xtensa-esp32-espidf` | 4 MB | 하드웨어 스펙 |
| `esp32c3-super-mini` | ESP32-C3 Super Mini | `esp32c3` | `riscv32imc-esp-espidf` | 4 MB | **제안 값** |
| `esp32s3` | ESP32-S3 (범용) | `esp32s3` | `xtensa-esp32s3-espidf` | 4 MB | 없음 |
| `esp32c6` | ESP32-C6 (범용) | `esp32c6` | `riscv32imac-esp-espidf` | 4 MB | 없음 |

- 플래시 크기는 파티션 테이블([cli.md](cli.md) 5.3)이 가정하는 4 MB다. 더 큰 플래시 보드도 4 MB 테이블로 동작한다.
- **범용 프로필**(핀맵 없음)은 빌드만 할 수 있다. 기기에서 DotBox로 동작하지 않으며, `build`/`flash`가 경고한다.

### 3.1 `esp32-devkitc-v4` 핀맵

"DotBox 게임기 스펙" 탭 그대로다. 상태 LED만 제안 값이다.

| 부품 | GPIO |
|---|---|
| WS2812B 데이터 | 13 |
| 조이스틱 X / Y | 32 / 33 (ADC1) |
| 조이스틱 버튼 | 25 |
| 부저 | 14 |
| 결합 감지 홀센서 | 26 |
| 연결 상태 LED | 27 (제안) |

### 3.2 `esp32c3-super-mini` 핀맵 (제안 값)

**실물 배선으로 확인하지 않은 제안 값이다.** 배선을 확정하면 이 표와 `board::BOARDS`를 함께 고친다.

| 부품 | GPIO | 근거 |
|---|---|---|
| 조이스틱 X / Y | 0 / 1 | ESP32-C3의 ADC1은 GPIO0~4뿐이다 |
| 조이스틱 버튼 | 3 | 내부 풀업 |
| 부저 | 5 | LEDC PWM |
| 결합 감지 홀센서 | 6 | |
| 연결 상태 LED | 7 | |
| WS2812B 데이터 | 10 | RMT 출력 |

피한 핀:

- GPIO2, 8, 9: 스트래핑 핀. GPIO8은 보드의 내장 LED, GPIO9는 BOOT 버튼에도 연결되어 있다.
- GPIO18, 19: 내장 USB(Serial/JTAG). 플래시와 로그에 쓴다.
- GPIO20, 21: UART0.
- GPIO4는 남은 유일한 ADC1 핀이라 아날로그 확장용 예비로 남긴다.
- GPIO4~7은 핀 JTAG와 겹치지만 디버깅은 내장 USB JTAG로 하므로 일반 GPIO로 쓴다.

C3는 코어가 하나이고 RAM이 원본 ESP32보다 작다. 성능과 메모리 여유는 실물로 확인해야 한다.

## 4. 보드 추가 방법

1. `crates/dotbox-core/src/board.rs`의 `BOARDS`에 항목을 추가한다.
   - `id`: ASCII 소문자·숫자·`-`. 명령줄과 `DOTBOX_BOARD` 값이 된다.
   - 새 칩이면 `Chip`에 변형을 추가하고 `mcu()`, `rust_target()`, `Chip::ALL`을 고친다.
   - `pins`: 실물 핀맵. 모르면 `None`(범용 프로필).
2. 테스트가 확인하는 규칙을 지킨다: id가 겹치지 않음, 핀이 겹치지 않음, 조이스틱은 그 칩의 ADC1 핀.
   스트래핑 핀과 USB·UART 핀은 피한다.
3. 새 칩이면 펌웨어 템플릿 `tools/dotbox-tools/templates/firmware/.cargo/config.toml.tmpl`에 `[target.<트리플>]` 절을 추가한다.
   테스트(`firmware_config_supports_every_board`)가 모든 보드의 타겟이 템플릿에 있는지 확인한다.
4. 이 문서의 3장 표와 `CHANGELOG.md`를 고친다.

## 5. 기존 프로젝트

보드 선택 기능 이전에 `dotbox new`로 만든 프로젝트의 `firmware/.cargo/config.toml`에는 `xtensa-esp32-espidf` 타겟만 있다.
다른 보드를 고르면 `build`/`flash`가 빌드 전에 멈추고 해결 방법을 안내한다. 새로 만든 프로젝트의 `[target.*]` 절을
옮겨 오면 된다. 기본 보드는 그대로 빌드된다.

## 6. 패널 배선

16×16 패널은 행 단위 지그재그이고 **짝수 행(0, 2, ...)이 오른쪽→왼쪽**이다(`pixel::Wiring::SerpentineFromRight`).
2026-12-10 ESP32 실기기에서 팀원이 확인했다. 패널을 바꿔 달라지면 `pixel::PANEL_WIRING`만 고친다.
보드마다 다르면 `Board`에 배선 항목을 추가한다.

## 7. 혼자 실행 (ESP32 한 대로 시험)

모듈 하나만으로 게임을 시험할 때 `dotbox_esp::run_with(make_games, Options { solo: true })`를 쓴다.

- 상대 모듈의 엔진을 같은 칩에서 함께 돌리고 메모리 안의 링크(`testing::loopback_pair`)로 잇는다. ESP-NOW는 켜지 않는다.
- 상대 엔진은 화면이 없고 조이스틱은 중앙에 둔다. 부저는 왼쪽(마스터) 엔진이 쓴다.
- 이 링크는 송신마다 할당하므로 개발·시험용이다. 배포 펌웨어는 `run`을 쓴다.

## 미결 사항

- `esp32c3-super-mini` 핀맵의 실물 확인.
- C3 등 단일 코어 칩에서 틱 예산과 메모리가 충분한지.
- 두 모듈이 서로 다른 보드인 경우. 지금은 두 모듈이 **같은 이미지**를 쓰므로 같은 보드여야 한다([pairing.md](pairing.md)).
