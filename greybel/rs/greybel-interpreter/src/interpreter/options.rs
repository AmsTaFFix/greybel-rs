use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use duplex_scheduler::Clock;
use greybel_core::{Dialect, PositionEncoding, SyntaxFeatures};
use greybel_documents::NativeImportMode;
use greybel_io::{GuiHost, NullGui, Stdin, Stdout};
use greybel_symbols::names::UNNAMED_SOURCE;

use crate::vm::{ProfileFlags, VmOptions};

#[derive(Clone)]
pub struct InterpreterOptions {
    /// GreyScript enables `import_code` and `classID` map labels.
    pub dialect: Dialect,
    pub target: String,
    pub params: Vec<String>,
    pub environment: HashMap<String, String>,
    pub strict_mode: bool,
    pub syntax_features: SyntaxFeatures,
    pub native_imports: NativeImportMode,
    pub debug: bool,
    pub profile: ProfileFlags,
    pub string_encoding: PositionEncoding,
    pub collection_threshold: usize,
    /// Grey Hack interrupts at this heap and call-frame byte limit but does not limit call nesting.
    pub memory_limit: usize,
    /// Defaults to the terminal on native targets and to null on wasm.
    pub stdout: Rc<dyn Stdout>,
    /// Defaults to the terminal on native targets and to null on wasm.
    pub stdin: Rc<dyn Stdin>,
    /// Grey Hack script-window host; the default discards windows and emits no events.
    pub gui: Rc<dyn GuiHost>,
    pub clock: Rc<dyn Clock>,
}

impl InterpreterOptions {
    #[must_use]
    pub fn new(clock: Rc<dyn Clock>) -> Self {
        let vm = VmOptions::new(clock);

        Self {
            dialect: Dialect::Greybel,
            target: UNNAMED_SOURCE.to_owned(),
            params: Vec::new(),
            environment: HashMap::new(),
            strict_mode: false,
            syntax_features: SyntaxFeatures::ALL,
            native_imports: NativeImportMode::Evaluation,
            debug: false,
            profile: ProfileFlags::NONE,
            string_encoding: vm.string_encoding,
            collection_threshold: vm.collection_threshold,
            memory_limit: vm.memory_limit,
            stdout: vm.stdout,
            stdin: vm.stdin,
            gui: Rc::new(NullGui::default()),
            clock: vm.clock,
        }
    }
}

impl fmt::Debug for InterpreterOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InterpreterOptions")
            .field("dialect", &self.dialect)
            .field("target", &self.target)
            .field("params", &self.params)
            .field("environment", &self.environment)
            .field("strict_mode", &self.strict_mode)
            .field("syntax_features", &self.syntax_features)
            .field("native_imports", &self.native_imports)
            .field("debug", &self.debug)
            .field("profile", &self.profile)
            .field("string_encoding", &self.string_encoding)
            .field("collection_threshold", &self.collection_threshold)
            .field("memory_limit", &self.memory_limit)
            .finish_non_exhaustive()
    }
}
