use std::time::Duration;

use greybel_mcp::ServerOptions;
use greybel_test_support::port::PortProbe;
use serde_json::json;

use crate::support::code::{create_project, format_path};
use crate::support::import::{DeployHook, ImportProject};
use crate::support::{Client, create_options, run};

#[test]
fn should_end_an_import_with_a_progress_token() {
    let folder = create_project("import-progress");
    let port = PortProbe::find();

    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port,
            ..create_options()
        })
        .await;
        let call = client.call_with_progress(
            "import_into_game",
            json!({ "path": format_path(&folder, "main.src") }),
            1,
        );
        let (text, is_error) = tokio::time::timeout(Duration::from_secs(60), call)
            .await
            .expect("the import ends");

        assert!(is_error, "{text}");
    });
}

#[test]
fn should_import_a_split_build_folder_where_its_import_code_paths_point() {
    let folder = ImportProject::create("import-split", "/home/test", true);
    let hook = DeployHook::start();

    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.hook.port,
            ..create_options()
        })
        .await;
        let (build, import) = ImportProject::build_and_import(&mut client, &folder).await;
        let resources = ImportProject::read_ingame_folder(&build);

        assert!(build.contains("main.2.src"), "{build}");
        assert_eq!(
            import,
            format!(
                "Imported 5 files of the build output folder {} where the build placed them: its program files into \
                 {resources}, where their `import_code` paths point, and 1 other file into /home/test.",
                format_path(&folder, "build")
            )
        );

        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": hook.create_install_code("/main.src", "/home/test") }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("build: \n") && text.contains(ImportProject::OUTPUT),
            "{import}\n{text}"
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_import_a_build_folder_with_an_import_code_file_that_compiles() {
    let folder = ImportProject::create("import-unsplit", "/home/test", false);
    let hook = DeployHook::start();

    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.hook.port,
            ..create_options()
        })
        .await;
        let (_, import) = ImportProject::build_and_import(&mut client, &folder).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": hook.create_install_code("/main.src", "/home/test") }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("build: \n") && text.contains(ImportProject::OUTPUT),
            "{import}\n{text}"
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_note_that_a_build_folder_ignores_the_ingame_directory() {
    let folder = ImportProject::create("import-directory", "/home/test", true);
    let hook = DeployHook::start();

    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.hook.port,
            ..create_options()
        })
        .await;
        let (build, is_build_error) = client
            .call(
                "build",
                json!({ "path": format_path(&folder, "main.src"), "output": format_path(&folder, "build") }),
            )
            .await;

        assert!(!is_build_error, "{build}");

        let (import, is_error) = client
            .call(
                "import_into_game",
                json!({ "path": format_path(&folder, "build"), "ingame_directory": "/root/other" }),
            )
            .await;

        assert!(!is_error, "{import}");
        assert!(
            import.ends_with(
                "\n`ingame_directory` /root/other doesn't apply to a build output folder; build with \
                 `ingame_directory` to choose its folder."
            ),
            "{build}\n{import}"
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}
