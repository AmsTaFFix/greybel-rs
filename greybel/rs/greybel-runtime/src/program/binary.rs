use greybel_core::{Dialect, SyntaxFeatures};
use greybel_documents::{AsyncResourceProvider, Uri};
use greybel_source_map::SourceMap;
use greybel_transpiler::{MultilineStringStyle as TranspiledStyle, TranspileOptions, Transpiler};
use greyhack_behaviour::{Import, inline_imports};
use greyscript_intrinsics::ProgramBinary;

use crate::protocol::{Launch, LaunchFailure, MultilineStringStyle};
use crate::uri::EditorUri as _;

/// Game binaries retain `debugger` statements; only simulator binaries have modules such as `greybel:admin`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BinaryTarget {
    Simulator,
    #[cfg(feature = "game")]
    Game,
}

pub(crate) async fn build(
    launch: &Launch<'static>,
    provider: &impl AsyncResourceProvider,
    target: BinaryTarget,
) -> Result<ProgramBinary, LaunchFailure> {
    let entry = provider
        .resolve(&launch.entry.to_canonical())
        .await
        .map_err(|error| LaunchFailure::create_invalid(error.to_string()))?;
    let options = TranspileOptions {
        dialect: Dialect::GreyScript,
        environment: launch
            .variables
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect(),
        strict_mode: launch.strict_mode,
        syntax_features: SyntaxFeatures::without_names(
            launch
                .disabled_syntax
                .iter()
                .flat_map(|names| names.iter())
                .map(String::as_str),
        ),
        obfuscation: false,
        retain_debugger: target != BinaryTarget::Simulator,
        simulation: target == BinaryTarget::Simulator,
        multiline_string_style: match launch.multiline_strings {
            Some(MultilineStringStyle::Join) => TranspiledStyle::Join,
            Some(MultilineStringStyle::Concatenation) => TranspiledStyle::Concatenation,
            Some(MultilineStringStyle::Replace) | None => TranspiledStyle::Replace,
        },
        ..TranspileOptions::default()
    };
    let mut outputs = Transpiler::new(&options)
        .transpile_project_async(&entry, provider)
        .await
        .map_err(|error| LaunchFailure::create_invalid(error.to_string()))?
        .into_iter();
    let Some(main) = outputs.next() else {
        return Ok(ProgramBinary {
            code: String::new(),
            source_map: SourceMap::default(),
        });
    };
    let imports: Vec<Import> = outputs
        .map(|output| Import {
            path: output.target.slash_label(),
            code: output.code,
            source_map: output.source_map,
        })
        .collect();
    let (code, source_map) = inline_imports(main.code, main.source_map, &imports, None)
        .expect("code without a limit fits");

    Ok(ProgramBinary { code, source_map })
}

pub(crate) fn name_sources(binary: ProgramBinary, name: impl Fn(&Uri) -> String) -> ProgramBinary {
    ProgramBinary {
        source_map: binary.source_map.map_sources(|source| {
            Uri::parse(source).map_or_else(|_| source.to_owned(), |uri| name(&uri))
        }),
        ..binary
    }
}
