use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=MONO_REGEX_LIB_DIR");
    println!("cargo:rerun-if-env-changed=MONO_REGEX_DIST");
    if env::var_os("CARGO_FEATURE_DOTNET").is_none() {
        return;
    }

    let target = env::var("TARGET").expect("cargo sets TARGET");
    let Some(runtime_identifier) = resolve_runtime_identifier(&target) else {
        panic!("the .NET regex engine isn't built for {target}");
    };
    let is_windows = runtime_identifier.starts_with("win");
    let library_name = if is_windows {
        "MonoRegex.dll"
    } else if runtime_identifier.starts_with("osx") {
        "libMonoRegex.dylib"
    } else {
        "libMonoRegex.so"
    };

    let directory = match env::var_os("MONO_REGEX_LIB_DIR") {
        Some(directory) => PathBuf::from(directory),
        None => match env::var_os("MONO_REGEX_DIST") {
            Some(distribution_directory) => {
                PathBuf::from(distribution_directory).join(&runtime_identifier)
            }
            None => {
                panic!(
                    "set MONO_REGEX_LIB_DIR to the directory that contains the {runtime_identifier} library"
                )
            }
        },
    };
    let library = directory.join(library_name);

    println!("cargo:rerun-if-changed={}", library.display());
    assert!(
        library.is_file(),
        "{} is missing; build it with `make regex RIDS={runtime_identifier}` in `mono/dotnet/` or set MONO_REGEX_LIB_DIR",
        library.display()
    );

    let output_directory = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));

    std::fs::copy(&library, output_directory.join(library_name)).expect("copies the library");
    println!(
        "cargo:rustc-link-search=native={}",
        output_directory.display()
    );

    if !is_windows {
        println!("cargo:rustc-link-lib=dylib=MonoRegex");
    }

    println!("cargo:lib_dir={}", output_directory.display());
}

fn resolve_runtime_identifier(target: &str) -> Option<String> {
    let architecture = match target.split('-').next()? {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        _ => return None,
    };
    let operating_system = if target.contains("apple-darwin") {
        "osx"
    } else if target.contains("linux-gnu") {
        "linux"
    } else if target.contains("windows") {
        "win"
    } else {
        return None;
    };

    Some(format!("{operating_system}-{architecture}"))
}
