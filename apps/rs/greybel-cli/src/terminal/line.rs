use std::io::{self, BufRead, Write};

use greybel_io_terminal::KeyInput;
use tokio::sync::oneshot;

/// Reads on a separate thread so the runtime protocol connections progress while the user types.
pub struct TerminalLine {
    prompt: String,
}

impl TerminalLine {
    pub fn new(prompt: impl Into<String>) -> Self {
        Self {
            prompt: prompt.into(),
        }
    }

    pub async fn read(&self) -> Option<String> {
        KeyInput::exit();
        self.print_prompt();

        let (sender, receiver) = oneshot::channel();

        std::thread::spawn(move || {
            let mut line = String::new();
            let read = match io::stdin().lock().read_line(&mut line) {
                Ok(0) | Err(_) => None,
                Ok(_) => Some(line),
            };

            let _ = sender.send(read);
        });

        receiver.await.ok().flatten()
    }

    pub async fn read_command(&self) -> Option<String> {
        self.read().await.map(|line| line.trim().to_owned())
    }

    pub fn read_words(&self) -> io::Result<Vec<String>> {
        KeyInput::exit();
        self.print_prompt();

        let mut line = String::new();

        io::stdin().lock().read_line(&mut line)?;

        Ok(line.split_whitespace().map(ToOwned::to_owned).collect())
    }

    fn print_prompt(&self) {
        print!("{}", self.prompt);

        let _ = io::stdout().flush();
    }
}
