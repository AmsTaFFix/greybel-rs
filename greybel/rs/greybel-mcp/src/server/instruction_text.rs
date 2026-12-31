use std::fmt::Write as _;

use super::toolset::{ToolSelection, Toolset};

const INTRODUCTION: &str =
    "Tools for GreyScript, the language of the game Grey Hack, and MiniScript, which it extends";
const WORLD_SHELL: &str = " In the simulated world, a program runs as a computer user: `run.user` in `greybel.json` is `Root` \
     or `User`, and `get_shell(\"root\", \"test\")` opens that user's shell on the player's computer.";
const GAME_TOOLS: &str = "fix Grey Hack's setup for Greybel (doctor_fix, game) and import built files into the game \
                          (import_into_game)";
const SKILLS: &str = " Workflows for these tools are skills, readable as resources: greyscript-coder (writing code), \
                      greyscript-reviewer (reviewing), greyscript-qa (testing and debugging), greyscript-architect \
                      (project structure and builds), greyhack-assistant (responding to questions about the player's \
                      game by running code in it, and game setup) and greyhack-qa (testing in the game), each at \
                      `skill://<name>/SKILL.md`.";
const SKILL_TOOLSETS: &str =
    " greyscript-qa, greyhack-assistant and greyhack-qa need the run and session toolsets.";

/// The server's instructions, which describe the tools it lists and name the toolsets it omits, so an agent can tell
/// the user how to enable them.
pub(crate) struct InstructionText;

impl InstructionText {
    pub(crate) fn create(tools: &ToolSelection, allow_game: bool) -> String {
        let mut clauses: Vec<&str> = tools.sets().map(Self::describe_tools).collect();

        if allow_game {
            clauses.push(GAME_TOOLS);
        }

        let mut text = if clauses.is_empty() {
            format!("{INTRODUCTION}.")
        } else {
            format!("{INTRODUCTION}: {}.", Self::join(&clauses))
        };

        if tools.contains(Toolset::Run) || tools.contains(Toolset::Session) {
            text.push_str(WORLD_SHELL);
        }

        let absent_sets: Vec<Toolset> = tools.absent_sets().collect();

        if let Some(first_absent) = absent_sets.first() {
            let descriptions: Vec<String> = absent_sets
                .iter()
                .map(|set| format!("{} ({})", set.name(), Self::describe_absent(*set)))
                .collect();
            let suggestion: Vec<&str> = tools
                .sets()
                .chain(std::iter::once(*first_absent))
                .map(Toolset::name)
                .collect();

            let _ = write!(
                text,
                " This server omits the {} {}. When a task needs them, tell the user: the server enables them \
                 when started with `--tools` and the sets to enable, such as `greybel mcp --tools {}`, or `greybel \
                 mcp --tools all` for every set. Without that, `greybel mcp call <tool> '<JSON arguments>'` in a \
                 terminal calls any tool.",
                if descriptions.len() == 1 {
                    "toolset"
                } else {
                    "toolsets"
                },
                Self::join(&descriptions),
                suggestion.join(",")
            );
        }

        text.push_str(SKILLS);

        if !(tools.contains(Toolset::Run) && tools.contains(Toolset::Session)) {
            text.push_str(SKILL_TOOLSETS);
        }

        text
    }

    fn describe_tools(set: Toolset) -> &'static str {
        match set {
            Toolset::Code => {
                "look up the API (api_search, api_reference) and the scripting guide with Greybel's syntax features \
                 (guide_search, guide_read), check code for errors (check) and fix them (quick_fixes, apply_fix), \
                 navigate a project's code by symbol name (document_symbols, find_symbol, find_references, describe, \
                 call_hierarchy), rename symbols (rename), transform code (transform)"
            }
            Toolset::Build => {
                "build projects with what they import (build), pack their images for upload (pack) and translate \
                 lines of built files back to their source (source_position)"
            }
            Toolset::Run => {
                "run programs in a simulated Grey Hack world (run, also at breakpoints and for programs that share a \
                 world; run_tests for several cases; benchmark to time code)"
            }
            Toolset::Session => {
                "drive programs interactively in sessions that accept input on request, pause, step and evaluate \
                 code (session_start with kind run, debug or repl, then session_input, session_wait, \
                 session_evaluate and session_end)"
            }
            Toolset::World => "look at the simulated world's networks and computers (world)",
            Toolset::Setup => "check Greybel and Grey Hack's setup for it (doctor)",
        }
    }

    fn describe_absent(set: Toolset) -> &'static str {
        match set {
            Toolset::Code => {
                "the API and the guide, checks and fixes, symbol navigation, rename and transform: api_search, \
                 api_reference, guide_search, guide_read, check, quick_fixes, apply_fix, document_symbols, \
                 find_symbol, find_references, describe, call_hierarchy, rename, transform"
            }
            Toolset::Build => "builds: build, pack, source_position",
            Toolset::Run => {
                "running programs and test cases in the simulated world or the game: run, run_tests, benchmark"
            }
            Toolset::Session => {
                "interactive programs with input on request, debugging and a REPL: session_start and the other \
                 session_ tools"
            }
            Toolset::World => "the simulated world's networks, computers and saved worlds: world",
            Toolset::Setup => "the check of Greybel and Grey Hack's setup: doctor",
        }
    }

    fn join<T: AsRef<str>>(items: &[T]) -> String {
        match items {
            [] => String::new(),
            [item] => item.as_ref().to_owned(),
            [head @ .., last] => {
                let head: Vec<&str> = head.iter().map(AsRef::as_ref).collect();

                format!("{} and {}", head.join(", "), last.as_ref())
            }
        }
    }
}
