#![cfg(not(windows))]

use support::operations::{
    NamePair, PathListOperation, PathOperation, base, change, create_cases, create_outcome, inputs,
    list, strings, text,
};
use vscode_uri::{PosixPath, Uri, UriComponentContainer};

use crate::support;

#[test]
fn should_parse() {
    let inputs = inputs();

    let cases = create_cases(list(&inputs, "parse"), |input| {
        create_outcome(Uri::parse(text(input)))
    });

    insta::assert_yaml_snapshot!(cases);
}

#[test]
fn should_parse_strictly() {
    let inputs = inputs();

    let cases = create_cases(list(&inputs, "parse"), |input| {
        create_outcome(Uri::parse_strict(text(input)))
    });

    insta::assert_yaml_snapshot!(cases);
}

#[test]
fn should_build_file_uris() {
    let inputs = inputs();

    let cases = create_cases(list(&inputs, "file"), |input| {
        create_outcome(Ok(Uri::file(text(input))))
    });

    insta::assert_yaml_snapshot!(cases);
}

#[test]
fn should_build_from_components() {
    let inputs = inputs();

    let cases = create_cases(list(&inputs, "from"), |input| {
        let field = |name: &str| input.get(name).map(text).unwrap_or_default().to_owned();

        create_outcome(Uri::from_components(UriComponentContainer {
            scheme: field("scheme"),
            authority: field("authority"),
            path: field("path"),
            query: field("query"),
            fragment: field("fragment"),
        }))
    });

    insta::assert_yaml_snapshot!(cases);
}

#[test]
fn should_apply_changes() {
    let inputs = inputs();

    let cases = create_cases(list(&inputs, "with"), |input| {
        create_outcome(base(input).with(change(&input["change"])))
    });

    insta::assert_yaml_snapshot!(cases);
}

#[test]
fn should_join_paths() {
    let inputs = inputs();

    let cases = create_cases(list(&inputs, "joinPath"), |input| {
        create_outcome(base(input).join_path(&strings(&input["paths"])))
    });

    insta::assert_yaml_snapshot!(cases);
}

#[test]
fn should_resolve_paths() {
    let inputs = inputs();

    let cases = create_cases(list(&inputs, "resolvePath"), |input| {
        create_outcome(base(input).resolve_path(&strings(&input["paths"])))
    });

    insta::assert_yaml_snapshot!(cases);
}

#[test]
fn should_take_the_dirname() {
    let inputs = inputs();

    let cases = create_cases(list(&inputs, "dirname"), |input| {
        create_outcome(Uri::parse(text(input)).expect("a base").dirname())
    });

    insta::assert_yaml_snapshot!(cases);
}

#[test]
fn should_take_basename_and_extname() {
    let inputs = inputs();

    let cases = create_cases(list(&inputs, "names"), |input| {
        let uri = Uri::parse(text(input)).expect("a base");

        NamePair {
            basename: uri.basename().to_owned(),
            extname: uri.extname().to_owned(),
        }
    });

    insta::assert_yaml_snapshot!(cases);
}

#[test]
fn should_apply_posix_single_path_functions() {
    let inputs = inputs();
    let posix = &inputs["posix"];
    let functions: [(&str, PathOperation); 4] = [
        ("normalize", PosixPath::normalize),
        ("dirname", |path| PosixPath::dirname(path).to_owned()),
        ("basename", |path| PosixPath::basename(path).to_owned()),
        ("extname", |path| PosixPath::extname(path).to_owned()),
    ];

    let snapshots = functions.map(|(name, function)| {
        (
            name,
            create_cases(list(posix, name), |input| function(text(input))),
        )
    });

    for (name, cases) in snapshots {
        insta::assert_yaml_snapshot!(format!("posix_{name}"), cases);
    }
}

#[test]
fn should_apply_posix_multi_path_functions() {
    let inputs = inputs();
    let posix = &inputs["posix"];
    let functions: [(&str, PathListOperation); 2] =
        [("join", PosixPath::join), ("resolve", PosixPath::resolve)];

    let snapshots = functions.map(|(name, function)| {
        (
            name,
            create_cases(list(posix, name), |input| function(&strings(input))),
        )
    });

    for (name, cases) in snapshots {
        insta::assert_yaml_snapshot!(format!("posix_{name}"), cases);
    }
}
