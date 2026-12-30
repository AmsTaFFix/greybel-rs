use greybel_core::Dialect;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_transpiler::{BuildMode, TranspileOptions, Transpiler};

/// Two files in each layer load both files of the next one, so the paths through them double with every layer.
const LAYER_COUNT: usize = 64;

pub fn create_layers(load_file: impl Fn(&str) -> String) -> MemoryProvider {
    let mut provider = MemoryProvider::new();
    let load = |layer: usize| {
        ["a", "b"]
            .map(|file| load_file(&format!("{file}{layer}.src")))
            .join("\n")
    };

    provider.insert("/main.src", load(0));
    for layer in 0..LAYER_COUNT {
        for file in ["a", "b"] {
            let source = if layer + 1 < LAYER_COUNT {
                load(layer + 1)
            } else {
                format!("print \"last layer {file}\"")
            };

            provider.insert(&format!("/{file}{layer}.src"), source);
        }
    }

    provider
}

pub fn build(provider: &MemoryProvider, mode: BuildMode) -> String {
    let options = TranspileOptions {
        mode,
        dialect: Dialect::GreyScript,
        obfuscation: false,
        ..TranspileOptions::default()
    };
    let outputs = Transpiler::new(&options)
        .transpile_project(&MemoryProvider::create_uri("/main.src"), provider)
        .expect("a build");

    outputs
        .into_iter()
        .map(|output| output.code)
        .collect::<Vec<_>>()
        .join("\n")
}
