use std::cell::RefCell;
use std::io;
use std::rc::Rc;

use greybel_core::Dialect;
use greybel_documents::{AsyncResourceProvider, NativeImportMode, Uri};
use greybel_interpreter::{
    Interpreter, InterpreterError, InterpreterOptions, PrintOptions, Program, Stdout,
};

use super::register_game;
use crate::Game;

pub struct CapturedScript {
    pub output: String,
    pub error: Option<InterpreterError>,
}

#[derive(Clone)]
pub struct ChildRunner {
    options: InterpreterOptions,
}

impl ChildRunner {
    #[must_use]
    pub fn new(options: &InterpreterOptions) -> Self {
        Self {
            options: options.clone(),
        }
    }

    pub(crate) async fn compile(
        &self,
        target: &str,
        source: String,
    ) -> Result<Rc<Program>, InterpreterError> {
        create_child_interpreter(self.options.clone(), target, source)
            .compile()
            .await
    }

    pub async fn compile_check(
        &self,
        target: &str,
        source: String,
    ) -> Result<(), InterpreterError> {
        create_child_interpreter(self.options.clone(), target, source)
            .compile()
            .await
            .map(|_| ())
    }

    pub async fn run_and_capture(
        &self,
        target: &str,
        source: String,
        params: Vec<String>,
        game: Game,
    ) -> CapturedScript {
        let capture = Rc::new(CaptureStdout::default());
        let options = InterpreterOptions {
            params,
            stdout: Rc::clone(&capture) as Rc<dyn Stdout>,
            ..self.options.clone()
        };
        let error = self.run_with(options, target, source, game).await.err();

        CapturedScript {
            output: capture.take(),
            error,
        }
    }

    async fn run_with(
        &self,
        options: InterpreterOptions,
        target: &str,
        source: String,
        game: Game,
    ) -> Result<(), InterpreterError> {
        let mut interpreter = register_game(
            create_child_interpreter(options, target, source),
            self.clone(),
            game,
        );

        interpreter.run().await?;

        Ok(())
    }
}

fn create_child_interpreter(
    options: InterpreterOptions,
    target: &str,
    source: String,
) -> Interpreter<SingleSourceProvider> {
    let options = InterpreterOptions {
        dialect: Dialect::GreyScript,
        strict_mode: true,
        target: target.to_owned(),
        native_imports: NativeImportMode::Call,
        ..options
    };

    Interpreter::new(options, SingleSourceProvider::new(target, source))
}

#[derive(Default)]
struct CaptureStdout(RefCell<Vec<String>>);

impl CaptureStdout {
    fn take(&self) -> String {
        self.0.borrow().join("\n")
    }
}

impl Stdout for CaptureStdout {
    fn print(&self, text: &str, _options: PrintOptions) {
        self.0.borrow_mut().push(text.to_owned());
    }

    fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

pub struct SingleSourceProvider {
    entry: Uri,
    code: String,
}

impl SingleSourceProvider {
    #[must_use]
    pub fn new(target: &str, code: String) -> Self {
        Self {
            entry: Uri::memory(target),
            code,
        }
    }
}

impl AsyncResourceProvider for SingleSourceProvider {
    async fn resolve(&self, target: &str) -> io::Result<Uri> {
        Ok(Uri::memory(target))
    }

    async fn resolve_relative(&self, _source: &Uri, target: &str) -> io::Result<Uri> {
        Ok(Uri::memory(target))
    }

    async fn read(&self, uri: &Uri) -> io::Result<Option<String>> {
        Ok((*uri == self.entry).then(|| self.code.clone()))
    }
}
