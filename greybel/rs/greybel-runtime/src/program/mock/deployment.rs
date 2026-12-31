use std::io;
use std::rc::Rc;

use greybel_deploy::{DeployInput, DeployTarget, TargetFailure};
use greybel_interpreter::{Clock, InterpreterOptions, RunResult};
use greybel_io::{Echo, InputFuture, Key, PrintOptions, Stdin, Stdout};
use greyscript_intrinsics::protocol::ClientEnd;
use greyscript_intrinsics::{GreyHackInterpreter, ServerConnection, SingleSourceProvider};

pub(crate) struct WorldTarget<'a> {
    pub(crate) world: &'a ServerConnection,
    pub(crate) user: &'a str,
    pub(crate) clock: Rc<dyn Clock>,
}

struct ScriptInput(DeployInput);

struct SilentOutput;

impl Stdin for ScriptInput {
    fn read_line(&self, prompt: &str, _echo: Echo) -> InputFuture<String> {
        let input = self.0.respond(prompt);

        Box::pin(async move { input.map_err(|error| io::Error::other(error.to_string())) })
    }

    fn read_key(&self, _prompt: &str) -> InputFuture<Key> {
        Box::pin(async {
            Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "the deploy script reads lines only",
            ))
        })
    }
}

impl Stdout for SilentOutput {
    fn print(&self, _text: &str, _options: PrintOptions) {}

    fn clear(&self) {}
}

impl WorldTarget<'_> {
    const TARGET: &str = "greybel-deploy.src";
}

impl DeployTarget for WorldTarget<'_> {
    const DISPLAY_NAME: &str = "Greybel";

    async fn run(
        &self,
        script: &str,
        arguments: &[String],
        _title: Option<&str>,
        input: &DeployInput,
        _on_line: impl FnMut(&str),
    ) -> Result<Option<String>, TargetFailure> {
        let options = InterpreterOptions {
            target: Self::TARGET.to_owned(),
            params: arguments.to_vec(),
            stdout: Rc::new(SilentOutput),
            stdin: Rc::new(ScriptInput(input.clone())),
            ..InterpreterOptions::new(Rc::clone(&self.clock))
        };
        let mut game = match GreyHackInterpreter::start(
            self.world,
            self.user,
            options,
            SingleSourceProvider::new(Self::TARGET, script.to_owned()),
        )
        .await
        {
            Ok(game) => game,
            Err(error) => return Ok(Some(error.to_string())),
        };
        let interpreter = game.interpreter_mut();
        let mut result = match interpreter.compile().await {
            Ok(_) => interpreter.start().await.map(|()| RunResult::Complete),
            Err(error) => Err(error),
        };

        while matches!(result, Ok(RunResult::Complete)) && !game.has_ended() {
            result = game.resume().await;

            if matches!(result, Ok(RunResult::Complete)) {
                break;
            }
        }

        game.end(if result.is_ok() {
            ClientEnd::Finished
        } else {
            ClientEnd::Error
        })
        .await;

        Ok(result.err().map(|error| error.to_string()))
    }
}
