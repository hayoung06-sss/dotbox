//! `dotbox new`의 대화형 입력(`docs/cli.md` 6.1).
//!
//! 경로를 주지 않거나 `-i`를 주면, 옵션으로 정하지 않은 항목만 묻는다. 터미널이 아니면 묻지 않는다.
//! 묻는 순서와 기본값, 같은 일을 하는 명령 재구성은 순수 함수로 두고 테스트한다.

use std::io;
use std::path::{Path, PathBuf};

use dotbox_tools::manifest::validate_name;
use dotbox_tools::paths::{PROJECT_PATH_MAX_CHARS, path_issues};
use dotbox_tools::project::{EngineSource, NewOptions, OFFICIAL_ENGINE_GIT};
use dotbox_tools::{Board, board};

/// 대화로 물을 항목. 묻는 순서대로 나열한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// 프로젝트 이름과 만들 위치.
    Path,
    Engine,
    Firmware,
    /// 기본 대상 보드. 펌웨어를 만들 때만 묻는다.
    Board,
    Git,
}

/// 명령줄로 받은 값. `None`은 옵션을 주지 않은 항목이다.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NewArgs {
    /// 만들 디렉토리(`-C` 적용 후).
    pub path: Option<PathBuf>,
    pub name: Option<String>,
    pub engine: Option<EngineSource>,
    pub board: Option<&'static Board>,
    /// `--no-firmware`를 주면 `Some(false)`.
    pub firmware: Option<bool>,
    /// `--no-git`을 주면 `Some(false)`.
    pub git_init: Option<bool>,
}

/// 대화를 할지 정한다. 경로가 없는데 물을 수 없으면 사용법 오류 메시지를 돌려준다.
pub fn should_prompt(
    path_given: bool,
    interactive: bool,
    terminal: bool,
) -> Result<bool, &'static str> {
    match (path_given && !interactive, terminal) {
        (true, _) => Ok(false),
        (false, true) => Ok(true),
        (false, false) if path_given => Err("터미널이 아니라서 -i로 물을 수 없습니다"),
        (false, false) => Err(
            "터미널이 아니라서 물을 수 없습니다. 만들 디렉토리를 지정하세요(예: dotbox new my-game)",
        ),
    }
}

impl NewArgs {
    /// 옵션으로 정하지 않아 물어야 할 항목. 보드는 펌웨어를 만들 수도 있을 때만 묻는다.
    pub fn missing(&self) -> Vec<Question> {
        let mut questions = Vec::new();
        if self.path.is_none() {
            questions.push(Question::Path);
        }
        if self.engine.is_none() {
            questions.push(Question::Engine);
        }
        if self.firmware.is_none() {
            questions.push(Question::Firmware);
        }
        if self.board.is_none() && self.firmware != Some(false) {
            questions.push(Question::Board);
        }
        if self.git_init.is_none() {
            questions.push(Question::Git);
        }
        questions
    }

    /// 빠진 항목을 기본값으로 채운다. 경로는 반드시 있어야 한다.
    /// 보드는 기본값이 없다(`dotbox.toml`에 적지 않고 빌드할 때 고른다).
    pub fn into_options(self) -> NewOptions {
        let firmware = self.firmware.unwrap_or(true);
        NewOptions {
            path: self.path.expect("path is asked or given"),
            name: self.name,
            engine: self.engine.unwrap_or_else(EngineSource::official),
            board: self.board.filter(|_| firmware),
            firmware,
            git_init: self.git_init.unwrap_or(true),
        }
    }
}

/// 같은 프로젝트를 대화 없이 만드는 명령. `-C` 없이 쓸 수 있게 전체 경로를 쓴다.
pub fn command_line(options: &NewOptions) -> String {
    let mut parts = vec![
        "dotbox new".to_owned(),
        quote(&options.path.display().to_string()),
    ];
    if let Some(name) = &options.name {
        parts.push(format!("--name {name}"));
    }
    match &options.engine {
        EngineSource::Git { url, rev } => {
            if url != OFFICIAL_ENGINE_GIT {
                parts.push(format!("--engine-git {}", quote(url)));
            }
            if let Some(rev) = rev {
                parts.push(format!("--engine-rev {}", quote(rev)));
            }
        }
        EngineSource::Path(dir) => parts.push(format!(
            "--engine-path {}",
            quote(&dir.display().to_string())
        )),
    }
    if let Some(board) = options.board {
        parts.push(format!("--board {}", board.id));
    }
    if !options.firmware {
        parts.push("--no-firmware".to_owned());
    }
    if !options.git_init {
        parts.push("--no-git".to_owned());
    }
    parts.join(" ")
}

fn quote(text: &str) -> String {
    if text.contains([' ', '"', '\'']) {
        format!("\"{text}\"")
    } else {
        text.to_owned()
    }
}

/// 만들기 전에 보여 줄 요약.
pub fn summary(options: &NewOptions) -> String {
    let engine = match &options.engine {
        EngineSource::Git { url, rev: None } => url.clone(),
        EngineSource::Git {
            url,
            rev: Some(rev),
        } => format!("{url} @ {rev}"),
        EngineSource::Path(dir) => format!("로컬 {}", dir.display()),
    };
    let firmware = match (options.firmware, options.board) {
        (false, _) => "만들지 않음".to_owned(),
        (true, Some(board)) => format!("만듦, 기본 보드 {}", board.id),
        (true, None) => "만듦, 보드는 빌드할 때 고름".to_owned(),
    };
    format!(
        "경로     {}\n엔진     {engine}\n펌웨어   {firmware}\ngit init {}",
        options.path.display(),
        if options.git_init { "함" } else { "안 함" },
    )
}

/// 엔진 소스 선택지.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EngineChoice {
    Official,
    Git,
    Local,
}

/// 보드 선택지. `None`은 빌드할 때 고르기.
type BoardChoice = Option<&'static Board>;

/// 빠진 항목을 묻는다. 사용자가 취소하면 `Ok(None)`.
/// `base`는 이름만 물었을 때 프로젝트를 만들 상위 디렉토리(`-C` 또는 현재 디렉토리)다.
pub fn prompt(args: NewArgs, base: &Path) -> io::Result<Option<NewOptions>> {
    cliclack::intro("dotbox new")?;
    match ask(args, base) {
        Ok(Some(options)) => {
            cliclack::outro(format!("다음부터 대화 없이: {}", command_line(&options)))?;
            Ok(Some(options))
        }
        Ok(None) => {
            cliclack::outro_cancel("프로젝트를 만들지 않았습니다")?;
            Ok(None)
        }
        Err(err) if err.kind() == io::ErrorKind::Interrupted => {
            cliclack::outro_cancel("프로젝트를 만들지 않았습니다")?;
            Ok(None)
        }
        Err(err) => Err(err),
    }
}

fn ask(args: NewArgs, base: &Path) -> io::Result<Option<NewOptions>> {
    let mut answers = args.clone();
    for question in args.missing() {
        match question {
            Question::Path => {
                let initial = args.name.clone().unwrap_or_else(|| "my-game".to_owned());
                let name: String = cliclack::input("프로젝트 이름")
                    .default_input(&initial)
                    .validate(|text: &String| {
                        validate_name(text.trim()).map_err(|err| err.message().to_owned())
                    })
                    .interact()?;
                let name = name.trim().to_owned();
                let parent: String = cliclack::input("어느 디렉토리 아래에 만들까요?")
                    .default_input(&base.display().to_string())
                    .interact()?;
                answers.path = Some(PathBuf::from(parent.trim()).join(&name));
                answers.name = Some(name);
            }
            Question::Engine => {
                let choice = cliclack::select("엔진을 어디서 가져올까요?")
                    .initial_value(EngineChoice::Official)
                    .item(
                        EngineChoice::Official,
                        "공식 git 저장소",
                        OFFICIAL_ENGINE_GIT,
                    )
                    .item(EngineChoice::Git, "다른 git 저장소", "포크, 브랜치, 태그")
                    .item(
                        EngineChoice::Local,
                        "로컬 엔진 저장소",
                        "엔진을 함께 고칠 때",
                    )
                    .interact()?;
                answers.engine = Some(match choice {
                    EngineChoice::Official => EngineSource::official(),
                    EngineChoice::Git => {
                        let url: String = cliclack::input("git 저장소 URL")
                            .default_input(OFFICIAL_ENGINE_GIT)
                            .interact()?;
                        let rev: String = cliclack::input("커밋, 태그 또는 브랜치")
                            .placeholder("비우면 기본 브랜치")
                            .required(false)
                            .interact()?;
                        let rev = rev.trim();
                        EngineSource::Git {
                            url: url.trim().to_owned(),
                            rev: (!rev.is_empty()).then(|| rev.to_owned()),
                        }
                    }
                    EngineChoice::Local => {
                        let dir: String = cliclack::input("엔진 저장소 루트 경로")
                            .validate(|text: &String| {
                                if Path::new(text.trim())
                                    .join("crates/dotbox-core/Cargo.toml")
                                    .is_file()
                                {
                                    Ok(())
                                } else {
                                    Err("crates/dotbox-core가 있는 엔진 저장소 루트가 아닙니다")
                                }
                            })
                            .interact()?;
                        EngineSource::Path(PathBuf::from(dir.trim()))
                    }
                });
            }
            Question::Firmware => {
                answers.firmware = Some(
                    cliclack::confirm("ESP32 펌웨어(firmware/)도 만들까요?")
                        .initial_value(true)
                        .interact()?,
                );
            }
            Question::Board if answers.firmware == Some(false) => {}
            Question::Board => {
                let mut select = cliclack::select("주로 쓸 보드를 고르세요")
                    .initial_value(Some(board::default_board()));
                for b in &board::BOARDS {
                    let hint = if std::ptr::eq(b, board::default_board()) {
                        "dotbox.toml에 기록 (기본)"
                    } else {
                        "dotbox.toml에 기록"
                    };
                    select = select.item(Some(b) as BoardChoice, b.name, hint);
                }
                answers.board = select
                    .item(None, "정하지 않음", "빌드할 때마다 고른다")
                    .interact()?;
            }
            Question::Git => {
                answers.git_init = Some(
                    cliclack::confirm("git 저장소를 만들까요?")
                        .initial_value(true)
                        .interact()?,
                );
            }
        }
    }

    let options = answers.into_options();
    if options.firmware {
        let resolved = std::path::absolute(&options.path).unwrap_or_else(|_| options.path.clone());
        for issue in path_issues(&resolved, PROJECT_PATH_MAX_CHARS) {
            cliclack::log::warning(format!(
                "{}. 펌웨어 빌드가 실패할 수 있습니다",
                issue.message()
            ))?;
        }
    }
    cliclack::note("만들 프로젝트", summary(&options))?;
    let proceed = cliclack::confirm("이대로 만들까요?")
        .initial_value(true)
        .interact()?;
    Ok(proceed.then_some(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c3() -> &'static Board {
        board::find("esp32c3-super-mini").unwrap()
    }

    #[test]
    fn prompts_only_without_path_or_with_interactive_flag() {
        assert_eq!(should_prompt(true, false, true), Ok(false));
        assert_eq!(should_prompt(true, false, false), Ok(false));
        assert_eq!(should_prompt(false, false, true), Ok(true));
        assert_eq!(should_prompt(true, true, true), Ok(true));
        assert!(should_prompt(false, false, false).is_err());
        assert!(should_prompt(true, true, false).is_err());
    }

    #[test]
    fn asks_everything_without_options() {
        assert_eq!(
            NewArgs::default().missing(),
            [
                Question::Path,
                Question::Engine,
                Question::Firmware,
                Question::Board,
                Question::Git
            ]
        );
    }

    #[test]
    fn skips_questions_answered_by_options() {
        let args = NewArgs {
            path: Some("snake".into()),
            engine: Some(EngineSource::official()),
            board: Some(c3()),
            git_init: Some(false),
            ..NewArgs::default()
        };
        assert_eq!(args.missing(), [Question::Firmware]);
    }

    #[test]
    fn no_board_question_without_firmware() {
        let args = NewArgs {
            firmware: Some(false),
            ..NewArgs::default()
        };
        assert!(!args.missing().contains(&Question::Board));
    }

    #[test]
    fn defaults_match_non_interactive_new() {
        let options = NewArgs {
            path: Some("snake".into()),
            ..NewArgs::default()
        }
        .into_options();
        assert_eq!(options.engine, EngineSource::official());
        assert!(options.firmware);
        assert!(options.git_init);
        assert_eq!(options.board, None);
    }

    #[test]
    fn board_is_dropped_without_firmware() {
        let options = NewArgs {
            path: Some("snake".into()),
            board: Some(c3()),
            firmware: Some(false),
            ..NewArgs::default()
        }
        .into_options();
        assert_eq!(options.board, None);
    }

    #[test]
    fn command_line_reproduces_options() {
        let options = NewOptions {
            path: PathBuf::from("C:/dbx/games/my game"),
            name: Some("snake".to_owned()),
            engine: EngineSource::Git {
                url: OFFICIAL_ENGINE_GIT.to_owned(),
                rev: Some("v0.1".to_owned()),
            },
            board: Some(c3()),
            firmware: true,
            git_init: false,
        };
        assert_eq!(
            command_line(&options),
            "dotbox new \"C:/dbx/games/my game\" --name snake --engine-rev v0.1 \
             --board esp32c3-super-mini --no-git"
        );

        let options = NewOptions {
            path: PathBuf::from("pong"),
            name: None,
            engine: EngineSource::Path(PathBuf::from("E:/DotBoxEngine")),
            board: None,
            firmware: false,
            git_init: true,
        };
        assert_eq!(
            command_line(&options),
            "dotbox new pong --engine-path E:/DotBoxEngine --no-firmware"
        );
    }

    #[test]
    fn summary_mentions_board_choice() {
        let mut options = NewArgs {
            path: Some("snake".into()),
            board: Some(c3()),
            ..NewArgs::default()
        }
        .into_options();
        assert!(summary(&options).contains("esp32c3-super-mini"));
        options.board = None;
        assert!(summary(&options).contains("빌드할 때"));
        options.firmware = false;
        assert!(summary(&options).contains("만들지 않음"));
    }
}
