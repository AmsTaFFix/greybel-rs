use greybel_io::{CensorMode, GuiEventKind, GuiWidget};
use greyhack_script_window::{GuiEventType, GuiOp, GuiWidgetType, WindowAction};

use crate::support::protocol::{protocol_login_form, zip};
use crate::support::{create_host, login_form, open};

#[test]
fn should_apply_protocol_ops_as_the_game_ops() {
    let mut host = create_host();

    host.apply_protocol(&protocol_login_form(), None, 0)
        .expect("the ops apply");
    host.update(0);

    assert_eq!(
        host.window().expect("the window").snapshot(),
        open(&login_form()).window().expect("the window").snapshot()
    );
}

#[test]
fn should_convert_the_names_that_differ_and_the_merged_setters() {
    let create = GuiOp::from_protocol(&greybel_io::GuiOp::CreateWindow {
        window: 2,
        title: "Title".to_owned(),
        program: "prog".to_owned(),
        width: 300,
        height: 200,
    });
    let add = GuiOp::from_protocol(&greybel_io::GuiOp::AddWidget {
        window: 2,
        id: "b".to_owned(),
        widget: GuiWidget::Button,
        parent: None,
        text: Some("Go".to_owned()),
        value: None,
        items: None,
        rows: None,
        enabled: Some(false),
        visible: Some(true),
        color: Some("#FF0000".to_owned()),
    });

    assert_eq!(create, GuiOp::create_window(2, "Title", "prog", 300, 200));
    assert_eq!(
        add,
        GuiOp::add_widget(2, "b", GuiWidgetType::Button, None)
            .with_text("Go")
            .with_interactable(false)
            .with_visible(true)
            .with_color("#FF0000")
    );
}

#[test]
fn should_decode_the_zipped_game_json() {
    let json = GuiOp::write(&login_form());

    for is_gzip in [true, false] {
        assert_eq!(
            GuiOp::parse_zip(&zip(&json, is_gzip)).expect("the ops decode"),
            login_form(),
            "gzip {is_gzip}"
        );
    }

    assert_eq!(GuiOp::parse_zip(&[]).expect("no ops"), []);
    assert!(GuiOp::parse_zip(&[1, 2, 3]).is_err());
}

#[test]
fn should_send_protocol_events() {
    let mut host = open(&login_form());

    host.perform(&WindowAction::Click {
        id: "ok".to_owned(),
    })
    .expect("the click");

    let event = host.update(0).remove(0);
    let message = event.to_protocol();

    assert_eq!(event.kind, GuiEventType::Click);
    assert_eq!(
        (message.window, message.id.as_deref(), message.kind),
        (1, Some("ok"), GuiEventKind::Click)
    );
    assert_eq!(message.values.get("user").map(String::as_str), Some("bob"));
    assert_eq!(message.values.len(), 4);
}

#[test]
fn should_censor_with_the_message_modes() {
    let mut host = create_host();
    let mut ops = protocol_login_form();

    if let greybel_io::GuiOp::AddWidget { text, .. } = &mut ops[1] {
        *text = Some("at 1.2.3.4".to_owned());
    }

    host.apply_protocol(&ops, Some(&[CensorMode::Ip]), 0)
        .expect("the ops apply");

    assert_eq!(
        host.window()
            .and_then(|window| window.widget("title"))
            .map(|widget| widget.text()),
        Some("at 1<mark=#534D4aFf>.2.3.</mark>4")
    );
}
