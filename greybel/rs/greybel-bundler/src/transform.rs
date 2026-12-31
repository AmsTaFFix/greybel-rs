use greybel_transpiler::{TranspileOptions, Transpiler};

use crate::build::Build;
use crate::error::Result;

pub fn transform(source: &str, options: &TranspileOptions) -> Result<String> {
    let options = TranspileOptions {
        excluded_names: Build::excluded_names(options),
        native_functions: Build::native_functions(options),
        ..options.clone()
    };

    Ok(Transpiler::new(&options).transpile(source)?)
}
