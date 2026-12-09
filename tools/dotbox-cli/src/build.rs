//! `dotbox build`의 선택 항목과 대화형 입력(`docs/cli.md` 6.4).
//!
//! 옵션으로 준 항목은 묻지 않는다. 모든 항목을 옵션으로 주거나, `--yes`이거나, 터미널이 아니면 묻지 않고
//! 빠진 항목은 기본값으로 채운다. 묻는 순서와 판정은 순수 함수로 두고 테스트한다.

use std::io;

use clap::builder::{PossibleValue, PossibleValuesParser, TypedValueParser};
use dotbox_tools::board::{self, Board};

/// 빌드 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Release,
    Debug,
}

impl Profile {
    pub fn is_release(self) -> bool {
        self == Self::Release
    }

    fn label(self) -> &'static str {
        match self {
            Self::Release => "릴리스",
            Self::Debug => "디버그",
        }
    }

    fn flag(self) -> &'static str {
        match self {
            Self::Release => "--release",
            Self::Debug => "--debug",
        }
    }
}

/// 대화로 물을 항목. 묻는 순서대로 나열한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    Board,
    Profile,
}

/// 명령줄로 받은 값. `None`은 옵션을 주지 않은 항목이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BuildArgs {
    pub board: Option<&'static Board>,
    pub profile: Option<Profile>,
}

/// 모든 항목이 정해진 빌드 설정.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildChoices {
    pub board: &'static Board,
    pub profile: Profile,
}

impl BuildArgs {
    /// 옵션으로 정하지 않아 물어야 할 항목.
    pub fn missing(&self) -> Vec<Question> {
        let mut questions = Vec::new();
        if self.board.is_none() {
            questions.push(Question::Board);
        }
        if self.profile.is_none() {
            questions.push(Question::Profile);
        }
        questions
    }

    /// 빠진 항목을 기본값으로 채운다.
    pub fn with_defaults(self) -> BuildChoices {
        BuildChoices {
            board: self.board.unwrap_or_else(board::default_board),
            profile: self.profile.unwrap_or(Profile::Release),
        }
    }
}

impl BuildChoices {
    /// 같은 빌드를 대화 없이 다시 하는 명령.
    pub fn command_line(&self) -> String {
        format!(
            "dotbox build --board {} {}",
            self.board.id,
            self.profile.flag()
        )
    }

    pub fn summary(&self) -> String {
        format!("보드 {}, {} 빌드", self.board.id, self.profile.label())
    }
}

/// 대화를 할지. 물을 항목이 있고, `--yes`가 아니고, 입력과 출력이 모두 터미널일 때만 묻는다.
pub fn should_prompt(args: &BuildArgs, yes: bool, terminal: bool) -> bool {
    !args.missing().is_empty() && !yes && terminal
}

/// `--board` 값 파서. 도움말에 보드 목록을 보여 준다.
pub fn board_value_parser() -> impl TypedValueParser<Value = &'static Board> {
    PossibleValuesParser::new(
        board::BOARDS
            .iter()
            .map(|b| PossibleValue::new(b.id).help(b.name)),
    )
    .map(|id| board::find(&id).expect("possible values come from BOARDS"))
}

fn board_hint(board: &Board) -> String {
    let mut hint = format!("{}, 플래시 {} MB", board.chip.mcu(), board.flash_mb);
    if board.pins.is_none() {
        hint.push_str(", 핀맵 없음: 빌드만 가능");
    }
    if std::ptr::eq(board, board::default_board()) {
        hint.push_str(" (기본)");
    }
    hint
}

/// 빠진 항목을 묻는다. 사용자가 취소하면 `Ok(None)`.
pub fn prompt(args: BuildArgs, project_name: &str) -> io::Result<Option<BuildChoices>> {
    cliclack::intro(format!("dotbox build · {project_name}"))?;
    match ask(args) {
        Ok(choices) => {
            cliclack::outro(format!(
                "{}\n   다음부터 대화 없이: {}",
                choices.summary(),
                choices.command_line()
            ))?;
            Ok(Some(choices))
        }
        Err(err) if err.kind() == io::ErrorKind::Interrupted => {
            cliclack::outro_cancel("빌드를 취소했습니다")?;
            Ok(None)
        }
        Err(err) => Err(err),
    }
}

fn ask(args: BuildArgs) -> io::Result<BuildChoices> {
    let mut answers = args;
    for question in args.missing() {
        match question {
            Question::Board => {
                let mut select = cliclack::select("어느 보드용으로 빌드할까요?")
                    .initial_value(board::default_board());
                for b in &board::BOARDS {
                    select = select.item(b, b.name, board_hint(b));
                }
                answers.board = Some(select.interact()?);
            }
            Question::Profile => {
                answers.profile = Some(
                    cliclack::select("빌드 종류를 고르세요")
                        .initial_value(Profile::Release)
                        .item(Profile::Release, "릴리스", "작고 빠름 (기본)")
                        .item(Profile::Debug, "디버그", "크고 느림, 디버그 정보 포함")
                        .interact()?,
                );
            }
        }
    }
    Ok(answers.with_defaults())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c3() -> &'static Board {
        board::find("esp32c3-super-mini").unwrap()
    }

    #[test]
    fn asks_everything_without_options() {
        let args = BuildArgs::default();
        assert_eq!(args.missing(), [Question::Board, Question::Profile]);
        assert!(should_prompt(&args, false, true));
    }

    #[test]
    fn skips_questions_answered_by_options() {
        let args = BuildArgs {
            board: Some(c3()),
            profile: None,
        };
        assert_eq!(args.missing(), [Question::Profile]);
        let args = BuildArgs {
            board: None,
            profile: Some(Profile::Debug),
        };
        assert_eq!(args.missing(), [Question::Board]);
    }

    #[test]
    fn no_prompt_when_all_options_given() {
        let args = BuildArgs {
            board: Some(c3()),
            profile: Some(Profile::Release),
        };
        assert!(args.missing().is_empty());
        assert!(!should_prompt(&args, false, true));
    }

    #[test]
    fn no_prompt_with_yes_or_without_terminal() {
        let args = BuildArgs::default();
        assert!(!should_prompt(&args, true, true));
        assert!(!should_prompt(&args, false, false));
    }

    #[test]
    fn defaults_fill_only_missing_items() {
        let choices = BuildArgs::default().with_defaults();
        assert_eq!(choices.board, board::default_board());
        assert_eq!(choices.profile, Profile::Release);

        let choices = BuildArgs {
            board: Some(c3()),
            profile: Some(Profile::Debug),
        }
        .with_defaults();
        assert_eq!(choices.board, c3());
        assert_eq!(choices.profile, Profile::Debug);
    }

    #[test]
    fn command_line_reproduces_choices() {
        let choices = BuildChoices {
            board: c3(),
            profile: Profile::Debug,
        };
        assert_eq!(
            choices.command_line(),
            "dotbox build --board esp32c3-super-mini --debug"
        );
    }

    #[test]
    fn board_hint_marks_generic_and_default() {
        assert!(board_hint(board::default_board()).contains("(기본)"));
        assert!(board_hint(board::find("esp32s3").unwrap()).contains("핀맵 없음"));
        assert!(!board_hint(c3()).contains("핀맵 없음"));
    }
}
