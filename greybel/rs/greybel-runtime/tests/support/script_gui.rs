use std::rc::Rc;
use std::time::Duration;

use greybel_io::{GuiHost, GuiOp, GuiWidget};
use greybel_io_web::PageGuiServer;
use greybel_test_support::game::headless::RUN_TIME;
use greyhack_script_window::{
    Appearance, Censor, GuiOp as WindowOp, GuiWidgetType, ScriptWindow, WindowHost,
};

use super::editor::{Exit, Launch};
use super::script_page::ScriptPage;
use super::{Harness, MAIN, create_mock_launch};

#[derive(Debug, Clone, PartialEq)]
pub struct GuiRun {
    pub output: String,
    pub error: Option<String>,
    pub ops: Vec<GuiOp>,
}

pub struct GuiParity;

impl GuiParity {
    const STEP: Duration = Duration::from_millis(50);

    pub fn simulate(code: &str, page: &Rc<ScriptPage>) -> GuiRun {
        let (mut harness, _server) = Self::create_harness(code, page);
        // As `launch_in_game`, which names the game's program `runtime`.
        let launch = harness.send_launch(&Launch {
            program_name: "runtime".into(),
            ..create_mock_launch(false, false)
        });
        let exit = harness.wait_with_advance(launch, Self::STEP);

        Self::finish(&harness, exit.ok(), page)
    }

    pub async fn play(port: u16, code: &str, page: &Rc<ScriptPage>) -> GuiRun {
        let (mut harness, _server) = Self::create_harness(code, page);
        let launch = harness.launch_in_game(port, false);
        let exit = harness.wait_on_io(launch, RUN_TIME).await;

        Self::finish(&harness, exit.ok(), page)
    }

    fn create_harness(code: &str, page: &Rc<ScriptPage>) -> (Harness, PageGuiServer) {
        let harness = Harness::new(&[(MAIN, code)]);
        let server = PageGuiServer::serve(
            &harness.page(),
            &harness.scheduler(),
            Rc::clone(page) as Rc<dyn GuiHost>,
        );

        (harness, server)
    }

    fn finish(harness: &Harness, exit: Option<Exit>, page: &ScriptPage) -> GuiRun {
        let error = match exit {
            Some(Exit::Completion) => None,
            Some(Exit::Crash { message, .. }) => Some(message),
            other => panic!("{other:?}"),
        };

        GuiRun {
            output: harness.terminal.print_log.borrow().join("\n"),
            error,
            ops: page.ops(),
        }
    }

    pub fn show(ops: &[GuiOp]) -> Vec<String> {
        let mut host = WindowHost::new(Appearance::game(), Censor::from_modes([]));
        let ops: Vec<WindowOp> = ops.iter().map(Self::convert_op).collect();

        host.apply(&ops, 0)
            .expect("the game's client applies the ops");

        host.history().map(ScriptWindow::dump).collect()
    }

    fn convert_op(op: &GuiOp) -> WindowOp {
        match op.clone() {
            GuiOp::CreateWindow {
                window,
                title,
                program,
                width,
                height,
            } => WindowOp::create_window(
                Self::convert(window),
                &title,
                &program,
                Self::convert(width),
                Self::convert(height),
            ),
            GuiOp::AddWidget {
                window,
                id,
                widget,
                parent,
                text,
                value,
                items,
                rows,
                enabled,
                visible,
                color,
            } => WindowOp {
                text,
                value,
                items,
                rows: rows.map_or(0, Self::convert),
                enabled,
                visible,
                color,
                ..WindowOp::add_widget(
                    Self::convert(window),
                    &id,
                    Self::convert_widget(widget),
                    parent.as_deref(),
                )
            },
            GuiOp::SetWidget {
                window,
                id,
                text,
                value,
                items,
                enabled,
                visible,
                color,
            } => WindowOp {
                text,
                value,
                items,
                enabled,
                visible,
                color,
                ..WindowOp::set_widget(Self::convert(window), &id)
            },
            GuiOp::ShowWindow { window } => WindowOp::show_window(Self::convert(window)),
            GuiOp::CloseWindow { window } => WindowOp::close_window(Self::convert(window)),
            GuiOp::RemoveWidget { window, id } => {
                WindowOp::remove_widget(Self::convert(window), &id)
            }
        }
    }

    fn convert(value: u32) -> i32 {
        i32::try_from(value).expect("a window number fits in an Int32")
    }

    fn convert_widget(widget: GuiWidget) -> GuiWidgetType {
        GuiWidgetType::ALL[widget as usize]
    }
}
