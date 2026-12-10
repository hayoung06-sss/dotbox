//! `dotbox new`, `dotbox build` 대화형 마법사.

use std::path::{Path, PathBuf};

use dialoguer::{Confirm, Input, Select, theme::ColorfulTheme};
use dotbox_tools::Project;
use dotbox_tools::board::Board;
use dotbox_tools::manifest::validate_name;
use dotbox_tools::paths::{PROJECT_PATH_MAX_CHARS, path_issues};
use dotbox_tools::project::{EngineSource, NewOptions, OFFICIAL_ENGINE_GIT};

/// 대화형 빌드 마법사에서 수집한 빌드 설정.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildOptions {
    pub project_dir: PathBuf,
    pub release: bool,
    pub verbose: bool,
}

/// `dotbox new` 대화형 프롬프트로 `NewOptions`를 수집한다. 취소하면 `Ok(None)`을 돌려준다.
pub fn prompt_new_options(
    default_parent: Option<&Path>,
    default_name: Option<&str>,
) -> dotbox_tools::Result<Option<NewOptions>> {
    let theme = ColorfulTheme::default();
    let initial_name = default_name.unwrap_or("my-game").to_owned();
    let initial_parent = default_parent
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| ".".to_owned());

    // stdout에는 최종 경로만 출력하는 CLI 규칙을 지키기 위해 안내는 stderr로 출력
    eprintln!("DotBox 새 프로젝트 마법사 (취소: Ctrl+C)\n");

    // 1) 프로젝트 이름 입력 및 실시간 규칙 검사
    let name: String = Input::with_theme(&theme)
        .with_prompt("프로젝트 이름 (소문자, 숫자, '-')")
        .default(initial_name)
        .validate_with(|input: &String| {
            validate_name(input.trim()).map_err(|err| err.message().to_owned())
        })
        .interact_text()
        .map_err(|err| dotbox_tools::Error::new(format!("이름 입력 실패: {err}")))?;
    let name = name.trim().to_owned();

    // 2) 생성할 상위 폴더 입력
    let parent_dir: String = Input::with_theme(&theme)
        .with_prompt("생성 위치 (상위 폴더)")
        .default(initial_parent)
        .interact_text()
        .map_err(|err| dotbox_tools::Error::new(format!("경로 입력 실패: {err}")))?;
    let target_path = PathBuf::from(parent_dir.trim()).join(&name);

    // 3) 엔진 소스 선택 (화살표 키)
    let source_items = ["공식 Git 저장소 (기본)", "커스텀 Git URL", "로컬 엔진 경로"];
    let source_idx = Select::with_theme(&theme)
        .with_prompt("엔진 소스")
        .items(source_items)
        .default(0)
        .interact()
        .map_err(|err| dotbox_tools::Error::new(format!("엔진 소스 선택 실패: {err}")))?;

    let engine = match source_idx {
        0 => EngineSource::Git {
            url: OFFICIAL_ENGINE_GIT.to_owned(),
            rev: None,
        },
        1 => {
            // 커스텀 Git URL 및 선택적 커밋/태그 입력
            let url: String = Input::with_theme(&theme)
                .with_prompt("Git 저장소 URL")
                .default(OFFICIAL_ENGINE_GIT.to_owned())
                .interact_text()
                .map_err(|err| dotbox_tools::Error::new(format!("Git URL 입력 실패: {err}")))?;
            let rev: String = Input::with_theme(&theme)
                .with_prompt("브랜치/태그/커밋 (비우면 기본 브랜치)")
                .allow_empty(true)
                .interact_text()
                .map_err(|err| dotbox_tools::Error::new(format!("Rev 입력 실패: {err}")))?;
            let rev = rev.trim();
            EngineSource::Git {
                url: url.trim().to_owned(),
                rev: (!rev.is_empty()).then(|| rev.to_owned()),
            }
        }
        _ => {
            // 로컬 엔진 저장소 루트 경로 입력
            let local_path: String = Input::with_theme(&theme)
                .with_prompt("로컬 엔진 저장소 루트 경로")
                .interact_text()
                .map_err(|err| dotbox_tools::Error::new(format!("로컬 경로 입력 실패: {err}")))?;
            EngineSource::Path(PathBuf::from(local_path.trim()))
        }
    };

    // 4) 펌웨어 포함 여부 확인
    let firmware = Confirm::with_theme(&theme)
        .with_prompt("ESP32 펌웨어(firmware/)를 포함할까요?")
        .default(true)
        .interact()
        .map_err(|err| dotbox_tools::Error::new(format!("펌웨어 옵션 입력 실패: {err}")))?;

    // 4-1) 펌웨어 포함 시 대상 ESP32 보드 선택 (화살표 키)
    let board = if firmware {
        let board_labels = Board::ALL.map(Board::display_name);
        let board_idx = Select::with_theme(&theme)
            .with_prompt("대상 ESP32 보드")
            .items(board_labels)
            .default(0)
            .interact()
            .map_err(|err| dotbox_tools::Error::new(format!("보드 선택 실패: {err}")))?;
        Board::ALL[board_idx]
    } else {
        Board::default()
    };

    // 펌웨어 포함 시 한글·공백·OneDrive·길이 문제를 생성 전에 미리 경고
    if firmware {
        let resolved = std::path::absolute(&target_path).unwrap_or_else(|_| target_path.clone());
        let issues = path_issues(&resolved, PROJECT_PATH_MAX_CHARS);
        if !issues.is_empty() {
            eprintln!("\n경고: 펌웨어 빌드 시 경로 문제가 발생할 수 있습니다:");
            for issue in issues {
                eprintln!("  - {}", issue.message());
            }
            eprintln!();
        }
    }

    // 5) git init 여부 확인
    let git_init = Confirm::with_theme(&theme)
        .with_prompt("git 저장소를 초기화할까요?")
        .default(true)
        .interact()
        .map_err(|err| dotbox_tools::Error::new(format!("git 옵션 입력 실패: {err}")))?;

    let options = NewOptions {
        path: target_path,
        name: Some(name),
        engine,
        board,
        firmware,
        git_init,
    };

    // 6) 최종 설정 요약 출력 후 생성 확정
    eprintln!("\n{}", format_summary(&options));
    let proceed = Confirm::with_theme(&theme)
        .with_prompt("이 설정으로 프로젝트를 생성할까요?")
        .default(true)
        .interact()
        .map_err(|err| dotbox_tools::Error::new(format!("생성 확인 입력 실패: {err}")))?;

    if proceed { Ok(Some(options)) } else { Ok(None) }
}

/// `dotbox build` 대화형 프롬프트로 `BuildOptions`를 수집한다. 취소하면 `Ok(None)`을 돌려준다.
pub fn prompt_build_options(
    default_dir: Option<&Path>,
    default_debug: bool,
    default_verbose: bool,
) -> dotbox_tools::Result<Option<BuildOptions>> {
    let theme = ColorfulTheme::default();

    // `-C` 인자 → 현재 디렉토리에서 찾은 프로젝트 루트 → `.` 순으로 기본 경로 결정
    let initial_dir = default_dir
        .map(|p| p.display().to_string())
        .or_else(|| {
            std::env::current_dir()
                .ok()
                .and_then(|cwd| Project::find_root(&cwd))
                .map(|root| root.display().to_string())
        })
        .unwrap_or_else(|| ".".to_owned());

    // stdout에는 최종 ELF 경로만 출력하는 CLI 규칙을 지키기 위해 안내는 stderr로 출력
    eprintln!("DotBox 펌웨어 빌드 마법사 (취소: Ctrl+C)\n");

    // 1) 빌드할 프로젝트 경로 입력 및 `dotbox.toml` 존재 여부 실시간 검사
    let project_dir_input: String = Input::with_theme(&theme)
        .with_prompt("빌드할 게임 프로젝트 경로")
        .default(initial_dir)
        .validate_with(|input: &String| {
            Project::discover(Path::new(input.trim()))
                .map(|_| ())
                .map_err(|err| err.message().to_owned())
        })
        .interact_text()
        .map_err(|err| dotbox_tools::Error::new(format!("프로젝트 경로 입력 실패: {err}")))?;
    let project_dir = PathBuf::from(project_dir_input.trim());

    // 2) 빌드 프로필 선택 (화살표 키)
    let profile_items = [
        "릴리스 빌드 (Release, 권장 — 최적화)",
        "디버그 빌드 (Debug — 빠른 컴파일)",
    ];
    let profile_idx = Select::with_theme(&theme)
        .with_prompt("빌드 프로필")
        .items(profile_items)
        .default(usize::from(default_debug))
        .interact()
        .map_err(|err| dotbox_tools::Error::new(format!("빌드 프로필 선택 실패: {err}")))?;
    let release = profile_idx == 0;

    // 3) 외부 명령 상세 출력 여부 확인
    let verbose = Confirm::with_theme(&theme)
        .with_prompt("실행하는 외부 명령(cargo)을 자세히 표시할까요?")
        .default(default_verbose)
        .interact()
        .map_err(|err| dotbox_tools::Error::new(format!("상세 출력 옵션 입력 실패: {err}")))?;

    let options = BuildOptions {
        project_dir,
        release,
        verbose,
    };

    // 4) 최종 빌드 설정 요약 출력 후 실행 확정
    eprintln!("\n{}", format_build_summary(&options));
    let proceed = Confirm::with_theme(&theme)
        .with_prompt("이 설정으로 펌웨어를 빌드할까요?")
        .default(true)
        .interact()
        .map_err(|err| dotbox_tools::Error::new(format!("빌드 확인 입력 실패: {err}")))?;

    if proceed { Ok(Some(options)) } else { Ok(None) }
}

/// 생성 전 사용자에게 보여 줄 요약 문자열을 만든다.
pub fn format_summary(options: &NewOptions) -> String {
    let engine_desc = match &options.engine {
        EngineSource::Git { url, rev: Some(r) } => format!("Git ({url} @ {r})"),
        EngineSource::Git { url, rev: None } => format!("Git ({url})"),
        EngineSource::Path(p) => format!("로컬 ({})", p.display()),
    };

    format!(
        "--- 생성 요약 ---\n\
         이름: {}\n\
         경로: {}\n\
         엔진: {}\n\
         펌웨어: {}\n\
         보드: {}\n\
         git init: {}",
        options.name.as_deref().unwrap_or("(자동)"),
        options.path.display(),
        engine_desc,
        if options.firmware { "포함" } else { "제외" },
        options.board,
        if options.git_init { "예" } else { "아니오" }
    )
}

/// 빌드 전 사용자에게 보여 줄 요약 문자열을 만든다.
pub fn format_build_summary(options: &BuildOptions) -> String {
    format!(
        "--- 빌드 요약 ---\n\
         프로젝트: {}\n\
         프로필: {}\n\
         상세 출력: {}",
        options.project_dir.display(),
        if options.release {
            "릴리스 (Release)"
        } else {
            "디버그 (Debug)"
        },
        if options.verbose { "예" } else { "아니오" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_summary_includes_core_settings() {
        let options = NewOptions {
            path: PathBuf::from("C:/dev/star-catch"),
            name: Some("star-catch".to_owned()),
            engine: EngineSource::Git {
                url: OFFICIAL_ENGINE_GIT.to_owned(),
                rev: None,
            },
            board: Board::Esp32C3SuperMini,
            firmware: false,
            git_init: true,
        };

        let text = format_summary(&options);
        assert!(text.contains("star-catch"));
        assert!(text.contains("esp32-c3-supermini"));
        assert!(text.contains("제외"));
        assert!(text.contains("예"));
    }

    #[test]
    fn format_build_summary_includes_core_settings() {
        let options = BuildOptions {
            project_dir: PathBuf::from("C:/dev/star-catch"),
            release: false,
            verbose: true,
        };

        let text = format_build_summary(&options);
        assert!(text.contains("star-catch"));
        assert!(text.contains("디버그"));
        assert!(text.contains("예"));
    }
}
