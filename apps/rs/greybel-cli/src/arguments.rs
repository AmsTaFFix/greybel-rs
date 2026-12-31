use std::ffi::OsString;

const LONG_NAMES: &[(&str, &str)] = &[
    ("-fe", "--file-extensions"),
    ("-ev", "--env-files"),
    ("-vr", "--env-vars"),
    ("-en", "--exclude-namespaces"),
    ("-dlo", "--disable-literals-optimization"),
    ("-dno", "--disable-namespaces-optimization"),
    ("-bkp", "--beautify-keep-parentheses"),
    ("-bi", "--beautify-indentation"),
    ("-bis", "--beautify-indentation-spaces"),
    ("-id", "--ingame-directory"),
    ("-mc", "--max-chars"),
    ("-ac", "--auto-compile"),
    ("-ai", "--allow-import"),
    ("-ci", "--create-ingame"),
    ("-pt", "--port"),
    ("-dbf", "--disable-build-folder"),
    ("-si", "--silent"),
    ("-of", "--output-filename"),
    ("-sm", "--strict-mode"),
    ("-et", "--env-type"),
    ("-pg", "--program-name"),
];

pub struct CommandLine {
    arguments: Vec<OsString>,
}

impl CommandLine {
    pub fn from_env() -> Self {
        Self {
            arguments: std::env::args_os().collect(),
        }
    }

    pub fn into_long_names(self) -> Vec<OsString> {
        let mut options = true;

        self.arguments
            .into_iter()
            .map(|argument| {
                if argument == "--" {
                    options = false;
                }

                let long_name = options
                    .then(|| argument.to_str())
                    .flatten()
                    .and_then(|text| LONG_NAMES.iter().find(|(short, _)| *short == text));

                long_name.map_or(argument, |(_, long)| OsString::from(long))
            })
            .collect()
    }
}
