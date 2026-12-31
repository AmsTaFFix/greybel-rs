use greybel_io::{CensorMode, GuiEventKind, GuiOp, GuiWidget};
use greyhack_message_hook_client::Payload;
use greyhack_message_hook_client::protocol::greyhack::GuiEventType;
use greyhack_script_window::{GuiOp as GameOp, GuiOpType, GuiWidgetType};
use typedef_core::Bytes;

pub(super) struct GameGui;

impl GameGui {
    /// Unknown `OS.StreamingMode` names censor nothing.
    pub(super) fn convert_streaming_modes(modes: &[String]) -> Vec<CensorMode> {
        modes
            .iter()
            .filter_map(|mode| match mode.as_str() {
                "IP" => Some(CensorMode::Ip),
                "URL" => Some(CensorMode::Url),
                "EMAIL" => Some(CensorMode::Email),
                "BANK" => Some(CensorMode::Bank),
                _ => None,
            })
            .collect()
    }

    /// `AppLauncher` zips `IdProcess.GuiOps` from `GuiState.TakePendingOps`; game window ids start at 1.
    pub(super) fn decode_ops(zip_ops: &Bytes) -> Result<Vec<GuiOp>, String> {
        let ops = GameOp::parse(&zip_ops.decode_text()).map_err(|error| error.to_string())?;

        Ok(ops.into_iter().filter_map(Self::convert_op).collect())
    }

    fn convert_op(op: GameOp) -> Option<GuiOp> {
        let window = u32::try_from(op.window).ok()?;
        let id = op.id.unwrap_or_default();

        Some(match op.op {
            GuiOpType::CreateWindow => GuiOp::CreateWindow {
                window,
                title: op.text.unwrap_or_default(),
                program: op.program.unwrap_or_default(),
                width: u32::try_from(op.width).unwrap_or(0),
                height: u32::try_from(op.height).unwrap_or(0),
            },
            // GuiState.AddWidget clamps rows to 3–20.
            GuiOpType::AddWidget => GuiOp::AddWidget {
                window,
                id,
                widget: Self::convert_widget(op.widget),
                parent: op.parent,
                text: op.text,
                value: op.value,
                items: op.items,
                rows: u32::try_from(op.rows).ok().filter(|rows| *rows > 0),
                enabled: op.enabled,
                visible: op.visible,
                color: op.color,
            },
            GuiOpType::SetWidget => GuiOp::SetWidget {
                window,
                id,
                text: op.text,
                value: op.value,
                items: op.items,
                enabled: op.enabled,
                visible: op.visible,
                color: op.color,
            },
            GuiOpType::ShowWindow => GuiOp::ShowWindow { window },
            GuiOpType::CloseWindow => GuiOp::CloseWindow { window },
            GuiOpType::RemoveWidget => GuiOp::RemoveWidget { window, id },
        })
    }

    fn convert_widget(widget: GuiWidgetType) -> GuiWidget {
        match widget {
            GuiWidgetType::Label => GuiWidget::Label,
            GuiWidgetType::Button => GuiWidget::Button,
            GuiWidgetType::Input => GuiWidget::Input,
            GuiWidgetType::Password => GuiWidget::Password,
            GuiWidgetType::Checkbox => GuiWidget::Checkbox,
            GuiWidgetType::Dropdown => GuiWidget::Dropdown,
            GuiWidgetType::List => GuiWidget::List,
            GuiWidgetType::Progress => GuiWidget::Progress,
            GuiWidgetType::Row => GuiWidget::Row,
            GuiWidgetType::Column => GuiWidget::Column,
            GuiWidgetType::TextArea => GuiWidget::TextArea,
        }
    }

    pub(super) fn convert_kind(kind: GuiEventKind) -> GuiEventType {
        match kind {
            GuiEventKind::Click => GuiEventType::Click,
            GuiEventKind::Close => GuiEventType::Close,
            GuiEventKind::Submit => GuiEventType::Submit,
            GuiEventKind::Change => GuiEventType::Change,
        }
    }
}
