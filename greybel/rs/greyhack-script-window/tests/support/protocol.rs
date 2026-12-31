use std::io::Write;

use flate2::Compression;
use flate2::write::GzEncoder;
use greybel_io::{GuiOp, GuiWidget};

/// The login form of `super::login_form` as the IO protocol's ops, as greyscript-intrinsics flushes them.
pub fn protocol_login_form() -> Vec<GuiOp> {
    let add = |id: &str, widget: GuiWidget, parent: Option<&str>| GuiOp::AddWidget {
        window: 1,
        id: id.to_owned(),
        widget,
        parent: parent.map(str::to_owned),
        text: None,
        value: None,
        items: None,
        rows: None,
        enabled: None,
        visible: None,
        color: None,
    };
    let with_values =
        |op: GuiOp, text: Option<&str>, value: Option<&str>, items: Option<&[&str]>| match op {
            GuiOp::AddWidget {
                window,
                id,
                widget,
                parent,
                rows,
                enabled,
                visible,
                color,
                ..
            } => GuiOp::AddWidget {
                window,
                id,
                widget,
                parent,
                text: text.map(str::to_owned),
                value: value.map(str::to_owned),
                items: items.map(|items| items.iter().map(|item| (*item).to_owned()).collect()),
                rows,
                enabled,
                visible,
                color,
            },
            other => other,
        };

    vec![
        GuiOp::CreateWindow {
            window: 1,
            title: "Login".to_owned(),
            program: "myprogram".to_owned(),
            width: 400,
            height: 300,
        },
        with_values(
            add("title", GuiWidget::Label, None),
            Some("Welcome <b>back</b>"),
            None,
            None,
        ),
        with_values(add("user", GuiWidget::Input, None), None, Some("bob"), None),
        with_values(
            add("pass", GuiWidget::Password, None),
            None,
            Some("secret"),
            None,
        ),
        add("opts", GuiWidget::Row, None),
        with_values(
            add("remember", GuiWidget::Checkbox, Some("opts")),
            Some("Remember me"),
            Some("1"),
            None,
        ),
        with_values(
            add("mode", GuiWidget::Dropdown, Some("opts")),
            None,
            Some("0"),
            Some(&["fast", "safe"]),
        ),
        with_values(add("ok", GuiWidget::Button, None), Some("OK"), None, None),
        GuiOp::ShowWindow { window: 1 },
    ]
}

/// `StringCompressor.Zip`: a mode byte, then gzip (1) or the UTF-8 text (0).
pub fn zip(text: &str, is_gzip: bool) -> Vec<u8> {
    if !is_gzip {
        return [&[0], text.as_bytes()].concat();
    }

    let mut archive = vec![1];
    let mut encoder = GzEncoder::new(&mut archive, Compression::default());

    encoder.write_all(text.as_bytes()).expect("a Vec writes");
    encoder.finish().expect("a Vec writes");

    archive
}
