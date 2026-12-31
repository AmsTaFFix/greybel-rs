use greybel_api_reference::ApiReference;
use greybel_api_reference::protocol::Search;

#[test]
fn should_read_the_same_sections_the_search_finds() {
    let reference = ApiReference::instance();
    let (overview, sections) = (reference.overview(), reference.sections());
    let matches = reference.search(&Search {
        query: "shell.host".into(),
        excluded_tags: Vec::new().into(),
    });

    assert_eq!(
        overview.contents.len() + overview.libraries.len(),
        sections.len()
    );
    assert!(
        matches
            .members
            .iter()
            .all(
                |path| sections.iter().any(|section| section.name == path.owner
                    && section
                        .members
                        .iter()
                        .any(|member| member.name == path.name))
            )
    );
}

#[test]
fn should_write_a_section_as_markdown() {
    let sections = ApiReference::instance().sections();
    let shell = sections
        .iter()
        .find(|section| section.name == "shell")
        .expect("a shell section");
    let markdown = shell.to_markdown("greyscript");

    assert!(markdown.starts_with("# shell\n"));
    assert!(markdown.contains("## `shell.host_computer(): computer`"));
    assert!(markdown.contains("```greyscript\n"));
}

#[test]
fn should_include_reverse_shell_removal_in_the_metaxploit_reference() {
    let sections = ApiReference::instance().sections();
    let metaxploit = sections
        .iter()
        .find(|section| section.name == "metaxploit")
        .expect("a metaxploit section");
    let markdown = metaxploit.to_markdown("greyscript");

    assert!(
        markdown.contains(
            "## `metaxploit.rshell_remove(shells?: list<shell> | null): string | number | null`"
        ),
        "{markdown}"
    );
    assert!(markdown.contains("removes every shell on the forwarded service port"));
}

#[test]
fn should_write_the_script_window_sections() {
    let sections = ApiReference::instance().sections();
    let markdown = |name: &str| {
        sections
            .iter()
            .find(|section| section.name == name)
            .unwrap_or_else(|| panic!("a {name} section"))
            .to_markdown("greyscript")
    };
    let (window, container, widget, general, event) = (
        markdown("window"),
        markdown("container"),
        markdown("widget"),
        markdown("general"),
        markdown("windowEvent"),
    );

    assert!(window.starts_with("# window\n"), "{window}");
    assert!(window.contains("`typeof` returns `\"window\"` for `window` objects."));
    assert!(
        window.contains("## `window.wait_event(): windowEvent | null`"),
        "{window}"
    );
    assert!(window.contains("## `window.add_row(id: string): container | string | null`"));
    assert!(
        event.contains("## `windowEvent.values: map<string,string | number>`"),
        "{event}"
    );
    assert!(event.contains("## `windowEvent.id: string | null`"));
    assert!(
        container.contains("## `container.remove(): number | null`"),
        "{container}"
    );
    assert!(
        widget.contains("## `widget.set_value(value: string | number): number | null`"),
        "{widget}"
    );
    assert!(general.contains(
        "## `general.create_window(title: string, width: number = 400, height: number = 300): window | string | null`"
    ), "{general}");
    assert!(general.contains(
        "## `general.add_label(self: window | container, id: string, text: string = \"\"): widget | string | null`"
    ));
}
