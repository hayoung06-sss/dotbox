# 변경 로그

이 프로젝트의 주요 변경 사항을 기록합니다.

형식은 [Keep a Changelog](https://keepachangelog.com/ko/1.1.0/)를 따르고,
버전은 [유의적 버전(SemVer)](https://semver.org/lang/ko/)을 따릅니다.

## 작성 규칙

- 새 변경은 항상 `[Unreleased]` 아래에 적습니다.
- 변경은 다음 분류 중 하나에 넣습니다. 내용이 없는 분류는 적지 않습니다.
  - `Added`: 새 기능
  - `Changed`: 기존 기능의 변경
  - `Deprecated`: 곧 제거될 기능
  - `Removed`: 제거된 기능
  - `Fixed`: 버그 수정
  - `Security`: 보안 관련 수정
- 게임 개발자(엔진 사용자)에게 영향을 주는 변경을 중심으로 적습니다. 공개 API가 깨지는 변경에는 **호환성 깨짐**이라고 표시합니다.
- 버전을 낼 때는 `[Unreleased]`의 내용을 `## [x.y.z] - YYYY-MM-DD` 절로 옮기고, 비어 있는 `[Unreleased]`를 새로 남깁니다.

## [Unreleased]

### Added

- Cargo 워크스페이스 구성: `crates/*`, `examples/*`
- `dotbox-core`: 엔진 본체 crate
- `dotbox-sim`: PC 실행기 `run(make_games)`. 마스터·슬레이브 엔진 두 개를 메모리 링크로 이어 한 창에 두 패널을 그린다.
  키보드 P1 WASD+Space, P2 방향키+Enter, F2 링크 끊기/잇기. `DOTBOX_SIM_HEADLESS_MS`로 창 없이 실행
- `examples/hello`: 두 플레이어가 각자 점을 움직이는 2인 예제
- README에 사용 방법 섹션 추가
- `dotbox-core`: 공통 오류 `Error`와 `Result`
- `dotbox-core::hal`: 하드웨어 트레잇 `Clock`, `Display`, `InputSource`, `Buzzer`, `Link`, `Storage`와 `Rgb`, `RawInput`
- `dotbox-core::display`: 고정 크기 `FrameBuffer`와 화면 레이아웃. 합체·분리와 관계없이 좌표계를 유지한다
  - `ScreenLayout::Wide`(기본): 32×16 화면을 두 패널에 나눠 표시
  - `ScreenLayout::Mirrored`: 16×16 화면을 두 패널에 똑같이 표시
  - `copy_panel(side, out)`으로 각 모듈이 자기 패널의 16×16 픽셀을 꺼낸다
- `dotbox-core::tick`: 고정 틱 스케줄러 `FixedTicker`(`TICK_MS` 16, 루프당 최대 3틱, 밀린 시간 폐기, 시계 순환 처리)
- `dotbox-core` 게임 API(`docs/game-api.md`)
  - `Game` 트레잇(`config`, `init`, `update`, `render`)과 `GameConfig`, `Context`(난수, 효과음, 레이아웃, `exit`)
  - `Games`: 펌웨어 하나에 여러 게임 등록. 게임이 하나면 메뉴 없이 바로 시작
  - `GameState`와 고정 버퍼 직렬화 `StateWriter`/`StateReader`(최대 200바이트)
  - 입력: `Input`/`PlayerInput`(4방향, 아날로그, 버튼 이벤트), 중립 보정·데드존·히스테리시스·디바운스
  - `Engine::step`: 마스터/슬레이브 루프, 핸드셰이크(빌드 일치 확인), `Input`/`State` 메시지, 연결 끊김 감지
  - 효과음 `Note`/`Sound`, 모듈 간 메시지 형식 `protocol`
  - `testing`: 화면 없이 게임을 돌리는 `Harness`, 메모리 링크 `loopback_pair`, 가짜 장치
- `dotbox-core::pairing`: 모듈 역할 레코드 `RoleRecord`(16바이트, CRC32). 펌웨어와 `dotbox flash`가 함께 쓴다
- `dotbox` CLI(`tools/dotbox-cli`)와 구현 라이브러리 `dotbox-tools`. 명세는 `docs/cli.md`
  - `dotbox new`: 게임 프로젝트(game, sim, firmware, assets, `dotbox.toml`) 생성. 게임 템플릿은 `Game` 구현과 테스트를 포함
  - `dotbox doctor`: Rust·ESP 툴체인, 경로(한글·공백·OneDrive·길이), 펌웨어 target-dir, 엔진 버전 점검. `--json` 지원
  - `dotbox run`: 시뮬레이터 실행
  - `dotbox build`, `dotbox flash --side left|right|both`, `dotbox monitor`: 펌웨어 빌드, 굽기와 역할 기록, 시리얼 모니터.
    `dotbox-esp`가 아직 없어 실기기 경로는 검증 전이다
  - `dotbox studio`: PATH의 `dotbox-studio` 실행
  - `dotbox build --board <BOARD> --release|--debug -y`: 대상 보드 선택. 옵션으로 주지 않은 항목은 터미널에서 대화로 묻고,
    `--yes`나 터미널이 아닐 때는 기본값을 쓴다. `dotbox flash --board <BOARD>`도 추가(기본 `esp32-devkitc-v4`)
- `dotbox-esp`(`platform/dotbox-esp`): ESP32 실행기 `run(make_games) -> !`. 펌웨어 빌드까지 확인했고 실기기 동작은 확인 전이다
  - WS2812B(RMT), 조이스틱(ADC1 원샷)과 버튼, 부저(LEDC), ESP-NOW 브로드캐스트 링크, 연결 상태 LED
  - 보드는 빌드 환경 변수 `DOTBOX_BOARD`로 고르고, 역할은 `dotbox` 파티션의 역할 레코드에서 읽는다(없으면 왼쪽)
  - 복구할 수 없는 오류는 로그를 남기고 재시작한다. 부팅할 때 리셋 원인과 `build_id`를 로그로 남긴다
- `dotbox-core`: `LinkState::status_led_on(now_ms)`. 상태 LED 깜박임 패턴(`docs/pairing.md` 4.2)
- `dotbox-core::board`: 보드 프로필(칩, Rust 타겟, 플래시 크기, 핀맵)과 빌드 환경 변수 `DOTBOX_BOARD`. 명세는 `docs/boards.md`
  - `esp32-devkitc-v4`(기본), `esp32c3-super-mini`(핀맵은 제안 값), 범용 `esp32s3`·`esp32c6`(핀맵 없음, 빌드만 가능)
  - 펌웨어 템플릿 `.cargo/config.toml`에 네 칩의 타겟 설정 추가. 이전에 만든 프로젝트는 기본 보드 외에는 `[target.*]` 절을 옮겨 와야 한다
- DotBox Studio(`tools/dotbox-studio`): egui 기반 개발 도구 GUI
  - egui 기반 GUI 에디터 기본 뼈대 및 워크스페이스 패키지 추가
  - 32×16·16×16 도트 캔버스 편집기, 팔레트, 패널 경계선 및 실기기 밝기 미리보기 추가
  - TTF/OTF 1비트 글꼴 변환기 및 32×16 실기기 미리보기 탭 추가
  - 단음 부저(Hz/ms) 효과음·멜로디 편집기 및 PC 스피커 구형파 재생 탭 추가
  - 시리얼 포트 감지, `dotbox doctor`/`run` 실행, 좌·우·양쪽 모듈 플래시를 지원하는 기기 패널 탭 추가

### Fixed

- 펌웨어 템플릿을 실제로 빌드하며 고쳤다. 이전에 `dotbox new`로 만든 프로젝트는 아래 네 파일을 새 템플릿대로 고쳐야 한다
  - `firmware/Cargo.toml`: `esp-idf-svc`를 직접 의존한다. 없으면 `build.rs`가 ESP-IDF 링크 설정을 찾지 못한다
  - `firmware/espflash.toml`: espflash 4 형식(`[idf_format_args]` 아래 `partition_table`)
  - `firmware/partitions.csv`: `dotbox` 파티션 부타입을 `0x40`에서 `undefined`로 바꿨다. espflash가 `0x40`을 읽지 못한다
  - `firmware/sdkconfig.defaults`: `CONFIG_FREERTOS_HZ=1000`(엔진 루프 2 ms 간격)
