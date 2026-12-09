//! 시뮬레이터 실행(`dotbox run`)과 펌웨어 빌드(`dotbox build`).

use std::path::PathBuf;
use std::process::Command;

use dotbox_core::board::{BOARD_ENV, Board};

use crate::doctor::{self, Level};
use crate::manifest::Project;
use crate::process;
use crate::{Error, Result};

/// `cargo run --manifest-path sim/Cargo.toml [--release] [-- args]`.
pub fn sim_run_command(project: &Project, release: bool, args: &[String]) -> Command {
    let mut command = Command::new("cargo");
    command
        .current_dir(project.root())
        .arg("run")
        .arg("--manifest-path")
        .arg(project.sim_dir().join("Cargo.toml"));
    if release {
        command.arg("--release");
    }
    if !args.is_empty() {
        command.arg("--").args(args);
    }
    command
}

/// 시뮬레이터로 게임을 실행한다.
pub fn run_sim(project: &Project, release: bool, args: &[String], verbose: bool) -> Result<()> {
    process::run(&mut sim_run_command(project, release, args), verbose)
}

/// 펌웨어 디렉토리에서
/// `cargo build --target <보드 타겟> --message-format=json-render-diagnostics [--release]`.
/// 작업 디렉토리가 `firmware/`라서 `rust-toolchain.toml`과 `.cargo/config.toml`이 적용된다.
/// `MCU`와 `DOTBOX_BOARD` 환경 변수는 `.cargo/config.toml`의 `[env]` 기본값보다 우선한다.
pub fn firmware_build_command(project: &Project, board: &Board, release: bool) -> Command {
    let mut command = Command::new("cargo");
    command
        .current_dir(project.firmware_dir())
        .env("MCU", board.chip.mcu())
        .env(BOARD_ENV, board.id)
        .arg("build")
        .arg("--target")
        .arg(board.chip.rust_target())
        .arg("--message-format=json-render-diagnostics");
    if release {
        command.arg("--release");
    }
    command
}

/// 보드를 고를 때 알려야 할 점. 핀맵이 없는 범용 프로필이면 경고 문구를 돌려준다.
pub fn board_warning(board: &Board) -> Option<String> {
    board.pins.is_none().then(|| {
        format!(
            "'{}'는 핀맵이 없는 범용 프로필입니다. 빌드는 되지만 기기에서는 DotBox로 동작하지 않습니다",
            board.id
        )
    })
}

/// `firmware/.cargo/config.toml`에 보드의 Rust 타겟 설정(`[target.<트리플>]`)이 있는지 검사한다.
/// 보드 선택 기능 이전에 만든 프로젝트에는 기본 보드의 타겟만 있다.
pub fn check_board_config(config: Option<&str>, board: &Board) -> Result<()> {
    let target = board.chip.rust_target();
    let has_target = config
        .and_then(|text| text.parse::<toml::Table>().ok())
        .and_then(|table| table.get("target")?.get(target).cloned())
        .is_some();
    if has_target {
        Ok(())
    } else {
        Err(Error::new(format!(
            "firmware/.cargo/config.toml에 '{}' 보드의 타겟 설정 [target.{target}]이 없습니다",
            board.id
        ))
        .with_hint(
            "dotbox new로 새 프로젝트를 만들어 firmware/.cargo/config.toml의 [target.*] 절을 옮겨 오세요",
        ))
    }
}

/// cargo JSON 메시지에서 `bin_name` 바이너리의 실행 파일 경로를 찾는다.
pub fn find_executable(cargo_stdout: &str, bin_name: &str) -> Option<PathBuf> {
    cargo_stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|msg| msg["reason"] == "compiler-artifact" && msg["target"]["name"] == bin_name)
        .filter_map(|msg| msg["executable"].as_str().map(PathBuf::from))
        .next_back()
}

/// 펌웨어 빌드 전 점검. ESP-IDF 빌드를 확실히 깨뜨리는 문제가 있으면 오류.
pub fn precheck_firmware(project: &Project, board: &Board) -> Result<()> {
    if !project.has_firmware() {
        return Err(Error::new(format!(
            "{}에 펌웨어 crate가 없습니다",
            project.firmware_dir().display()
        ))
        .with_hint(
            "dotbox new에서 --no-firmware 없이 만든 프로젝트에서만 펌웨어를 빌드할 수 있습니다",
        ));
    }
    let config = std::fs::read_to_string(project.firmware_dir().join(".cargo/config.toml")).ok();
    let checks = doctor::check_project_path(project.root())
        .into_iter()
        .chain([doctor::check_target_dir(config.as_deref(), cfg!(windows))]);
    let errors: Vec<String> = checks
        .filter(|check| check.level == Level::Error)
        .map(|check| format!("[{}] {}", check.id, check.message))
        .collect();
    if errors.is_empty() {
        check_board_config(config.as_deref(), board)
    } else {
        Err(Error::new(format!(
            "펌웨어를 빌드할 수 없는 환경입니다: {}",
            errors.join("; ")
        ))
        .with_hint("dotbox doctor로 자세한 내용을 확인하세요"))
    }
}

/// 펌웨어를 `board`용으로 빌드하고 ELF 경로를 돌려준다.
pub fn build_firmware(
    project: &Project,
    board: &Board,
    release: bool,
    verbose: bool,
) -> Result<PathBuf> {
    precheck_firmware(project, board)?;
    let stdout = process::run_capturing_stdout(
        &mut firmware_build_command(project, board, release),
        verbose,
    )?;
    let bin_name = project.firmware_package();
    find_executable(&stdout, &bin_name).ok_or_else(|| {
        Error::new(format!(
            "빌드 결과에서 '{bin_name}' 실행 파일을 찾지 못했습니다"
        ))
        .with_hint("firmware/Cargo.toml의 [[bin]] name이 '<프로젝트 이름>-firmware'인지 확인하세요")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{MANIFEST_FILE, Manifest};
    use crate::process::describe;
    use dotbox_core::board;
    use std::fs;

    fn project(dir: &std::path::Path) -> Project {
        fs::write(dir.join(MANIFEST_FILE), Manifest::new("snake").to_toml()).unwrap();
        Project::load(dir).unwrap()
    }

    #[test]
    fn sim_command_shape() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path());

        let command = sim_run_command(&project, false, &[]);
        let args: Vec<_> = command
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(command.get_program(), "cargo");
        assert_eq!(args[0], "run");
        assert_eq!(args[1], "--manifest-path");
        assert!(args[2].ends_with("Cargo.toml"));
        assert_eq!(args.len(), 3);
        assert_eq!(command.get_current_dir(), Some(project.root()));

        let command = sim_run_command(&project, true, &["--seed".to_owned(), "7".to_owned()]);
        assert!(describe(&command).ends_with("--release -- --seed 7"));
    }

    #[test]
    fn firmware_command_runs_in_firmware_dir() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path());
        let default = board::default_board();
        let command = firmware_build_command(&project, default, true);
        assert_eq!(
            command.get_current_dir(),
            Some(project.firmware_dir().as_path())
        );
        assert_eq!(
            describe(&command),
            "cargo build --target xtensa-esp32-espidf --message-format=json-render-diagnostics --release"
        );
        assert!(!describe(&firmware_build_command(&project, default, false)).contains("--release"));
    }

    #[test]
    fn firmware_command_follows_board() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path());
        let c3 = board::find("esp32c3-super-mini").unwrap();
        let command = firmware_build_command(&project, c3, true);
        assert!(describe(&command).contains("--target riscv32imc-esp-espidf"));
        let envs: Vec<_> = command
            .get_envs()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.map(|v| v.to_string_lossy().into_owned()),
                )
            })
            .collect();
        assert!(envs.contains(&("MCU".to_owned(), Some("esp32c3".to_owned()))));
        assert!(envs.contains(&(BOARD_ENV.to_owned(), Some("esp32c3-super-mini".to_owned()))));
    }

    #[test]
    fn warns_only_for_generic_boards() {
        assert_eq!(board_warning(board::default_board()), None);
        assert!(board_warning(board::find("esp32c6").unwrap()).is_some());
    }

    #[test]
    fn board_config_check_requires_target_section() {
        let c6 = board::find("esp32c6").unwrap();
        let old = "[build]
target = \"xtensa-esp32-espidf\"
[target.xtensa-esp32-espidf]
linker = \"ldproxy\"
";
        assert_eq!(
            check_board_config(Some(old), board::default_board()),
            Ok(())
        );
        let err = check_board_config(Some(old), c6).unwrap_err();
        assert!(err.message().contains("riscv32imac-esp-espidf"));
        assert!(err.hint().is_some());
        assert!(check_board_config(None, c6).is_err());
        assert!(check_board_config(Some("not toml ["), c6).is_err());
    }

    #[test]
    fn finds_executable_in_cargo_messages() {
        let stdout = [
            r#"{"reason":"compiler-artifact","target":{"name":"snake","kind":["lib"]},"executable":null}"#,
            "not json",
            r#"{"reason":"compiler-message","message":{}}"#,
            r#"{"reason":"compiler-artifact","target":{"name":"snake-firmware","kind":["bin"]},"executable":"C:/dbx/snake/xtensa-esp32-espidf/release/snake-firmware"}"#,
            r#"{"reason":"build-finished","success":true}"#,
        ]
        .join("\n");
        assert_eq!(
            find_executable(&stdout, "snake-firmware"),
            Some(PathBuf::from(
                "C:/dbx/snake/xtensa-esp32-espidf/release/snake-firmware"
            ))
        );
        assert_eq!(find_executable(&stdout, "other"), None);
        assert_eq!(find_executable("", "snake-firmware"), None);
    }

    #[test]
    fn precheck_requires_firmware_crate() {
        let dir = tempfile::tempdir().unwrap();
        let err = precheck_firmware(&project(dir.path()), board::default_board()).unwrap_err();
        assert!(err.message().contains("펌웨어 crate가 없습니다"));
    }

    #[test]
    fn precheck_rejects_missing_target_dir_on_windows() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path());
        let firmware = project.firmware_dir();
        fs::create_dir_all(firmware.join(".cargo")).unwrap();
        fs::write(firmware.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        fs::write(
            firmware.join(".cargo/config.toml"),
            "[build]\ntarget = \"x\"\n",
        )
        .unwrap();

        let result = precheck_firmware(&project, board::default_board());
        if cfg!(windows) {
            assert!(
                result
                    .unwrap_err()
                    .message()
                    .contains("firmware.target_dir")
            );
        }
    }
}
