use std::process::Command;

use clap::Args;

use crate::report::Failure;

#[derive(Debug, Args)]
pub struct UiCommand {
    /// Address of the web editor to open.
    #[arg(long, default_value = greybel_endpoints::EDITOR_SITE)]
    url: String,
}

impl UiCommand {
    pub fn run(self) -> Result<(), Failure> {
        match Self::create_browser_command(&self.url).status() {
            Ok(status) if status.success() => Ok(()),
            _ => Err(Failure::new(
                "Can't open a browser",
                format!("the web editor is at {}.", self.url),
            )),
        }
    }

    pub fn create_browser_command(url: &str) -> Command {
        if cfg!(target_os = "macos") {
            let mut command = Command::new("open");

            command.arg(url);

            command
        } else if cfg!(windows) {
            Self::create_windows_browser_command(url)
        } else {
            let mut command = Command::new("xdg-open");

            command.arg(url);

            command
        }
    }

    fn create_windows_browser_command(url: &str) -> Command {
        let mut command = Command::new("cmd");

        command.args(["/C", "start", ""]);
        command.arg(format!("\"{url}\""));

        command
    }
}

#[cfg(test)]
mod tests {
    use super::UiCommand;

    #[test]
    fn should_quote_the_windows_browser_url() {
        let url = "https://editor.greyscript.org/?theme=dark&file=main.src";
        let command = UiCommand::create_windows_browser_command(url);
        let arguments: Vec<_> = command.get_args().collect();

        assert_eq!(command.get_program(), "cmd");
        assert_eq!(
            arguments,
            [
                "/C",
                "start",
                "",
                "\"https://editor.greyscript.org/?theme=dark&file=main.src\""
            ]
        );
    }
}
