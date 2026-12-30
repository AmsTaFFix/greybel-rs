use std::borrow::Cow;
use std::io::Write;

use flate2::Compression;
use flate2::write::GzEncoder;
use greybel_io::{CensorMode, GuiOp, GuiWidget};
use greybel_io_web::protocol::client::ApplyGuiOps;
use greyhack_script_window::GuiOp as GameOp;
use greyhack_script_window_web::ScriptWindowView;
use typecast_binary::Binary;
use typecast_core::Codec;

use crate::support::{parse, request_ops};

#[test]
fn should_apply_protocol_messages_and_send_protocol_events() {
    let mut view = ScriptWindowView::new(None, None).expect("the bundle's setup");
    let message = ApplyGuiOps {
        ops: Cow::Owned(vec![
            GuiOp::CreateWindow {
                window: 4,
                title: "Ask 1.2.3.4".to_owned(),
                program: "ask".to_owned(),
                width: 300,
                height: 200,
            },
            GuiOp::AddWidget {
                window: 4,
                id: "ok".to_owned(),
                widget: GuiWidget::Button,
                parent: None,
                text: Some("OK at 1.2.3.4".to_owned()),
                value: None,
                items: None,
                rows: None,
                enabled: None,
                visible: None,
                color: None,
            },
            GuiOp::ShowWindow { window: 4 },
        ]),
        censor: Some(Cow::Owned(vec![CensorMode::Ip])),
    };

    view.apply_protocol(
        &Binary::to_bytes(&message).expect("the message encodes"),
        0.0,
    )
    .expect("the ops apply");
    view.update_protocol(0.0);
    view.key_down("Tab", false);
    view.key_down(" ", false);

    assert!(view.dump().contains("\"OK at 1<mark="), "{}", view.dump());
    assert_eq!(
        parse(&view.update_protocol(16.0)),
        parse(r#"[{"window":4,"id":"ok","kind":0,"values":{}}]"#)
    );
}

#[test]
fn should_apply_the_games_zipped_ops() {
    let mut view = ScriptWindowView::new(None, None).expect("the bundle's setup");
    let mut encoder = GzEncoder::new(vec![1], Compression::default());

    encoder
        .write_all(GameOp::write(&request_ops()).as_bytes())
        .expect("the ops zip");
    view.apply_zip(&encoder.finish().expect("the ops zip"), 0.0)
        .expect("the ops apply");
    view.update(0.0);

    assert_eq!(view.focus_order(), r#"["name","ok"]"#);
    assert!(view.apply_zip(&[1, 2, 3], 0.0).is_err());
}
