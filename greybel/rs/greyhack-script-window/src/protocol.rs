use std::io::Read;

use flate2::read::GzDecoder;
use greybel_io as io;

use crate::censor::{Censor, CensorMode};
use crate::model::{GuiEvent, GuiEventType, GuiOp, GuiOpType, GuiWidgetType};

#[derive(Debug)]
pub enum GameOpsError {
    Archive(std::io::Error),
    Json(serde_json::Error),
}

impl GuiOp {
    /// `StringCompressor.Unzip` then `JsonConvert.DeserializeObject<List<GuiOp>>`, as `PlayerClientMethods.GuiOpsClientRpc`
    /// reads its `zipOps`: a first byte of 0 marks UTF-8 text, any other gzip.
    pub fn parse_zip(bytes: &[u8]) -> Result<Vec<Self>, GameOpsError> {
        let Some((&mode, body)) = bytes.split_first() else {
            return Ok(Vec::new());
        };
        let text = if mode == 0 {
            String::from_utf8_lossy(body).into_owned()
        } else {
            let mut data = Vec::new();

            GzDecoder::new(body)
                .read_to_end(&mut data)
                .map_err(GameOpsError::Archive)?;

            String::from_utf8_lossy(&data).into_owned()
        };

        if text.is_empty() {
            return Ok(Vec::new());
        }

        Self::parse(&text).map_err(GameOpsError::Json)
    }

    /// An op of the IO protocol's `ApplyGuiOps` as the game's `GuiOp`: `CreateWindow.title` is the game's `text`, and
    /// fields the protocol omits are the game's defaults.
    #[must_use]
    pub fn from_protocol(op: &io::GuiOp) -> Self {
        let window = |window: u32| i32::try_from(window).unwrap_or(i32::MAX);
        let size = |size: u32| i32::try_from(size).unwrap_or(i32::MAX);

        match op {
            io::GuiOp::CreateWindow {
                window: id,
                title,
                program,
                width,
                height,
            } => Self::create_window(window(*id), title, program, size(*width), size(*height)),
            io::GuiOp::AddWidget {
                window: id,
                id: widget_id,
                widget,
                parent,
                text,
                value,
                items,
                rows,
                enabled,
                visible,
                color,
            } => Self {
                op: GuiOpType::AddWidget,
                window: window(*id),
                id: Some(widget_id.clone()),
                widget: GuiWidgetType::from_protocol(*widget),
                parent: parent.clone(),
                text: text.clone(),
                value: value.clone(),
                items: items.clone(),
                rows: rows.map_or(0, size),
                enabled: *enabled,
                visible: *visible,
                color: color.clone(),
                ..Self::default()
            },
            io::GuiOp::SetWidget {
                window: id,
                id: widget_id,
                text,
                value,
                items,
                enabled,
                visible,
                color,
            } => Self {
                op: GuiOpType::SetWidget,
                window: window(*id),
                id: Some(widget_id.clone()),
                text: text.clone(),
                value: value.clone(),
                items: items.clone(),
                enabled: *enabled,
                visible: *visible,
                color: color.clone(),
                ..Self::default()
            },
            io::GuiOp::ShowWindow { window: id } => Self::show_window(window(*id)),
            io::GuiOp::CloseWindow { window: id } => Self::close_window(window(*id)),
            io::GuiOp::RemoveWidget {
                window: id,
                id: widget_id,
            } => Self::remove_widget(window(*id), widget_id),
        }
    }
}

impl GuiWidgetType {
    #[must_use]
    pub const fn from_protocol(widget: io::GuiWidget) -> Self {
        match widget {
            io::GuiWidget::Label => Self::Label,
            io::GuiWidget::Button => Self::Button,
            io::GuiWidget::Input => Self::Input,
            io::GuiWidget::Password => Self::Password,
            io::GuiWidget::Checkbox => Self::Checkbox,
            io::GuiWidget::Dropdown => Self::Dropdown,
            io::GuiWidget::List => Self::List,
            io::GuiWidget::Progress => Self::Progress,
            io::GuiWidget::Row => Self::Row,
            io::GuiWidget::Column => Self::Column,
            io::GuiWidget::TextArea => Self::TextArea,
        }
    }
}

impl GuiEvent {
    #[must_use]
    pub fn to_protocol(&self) -> io::GuiEvent {
        io::GuiEvent {
            window: u32::try_from(self.window).unwrap_or_default(),
            id: self.id.clone(),
            kind: match self.kind {
                GuiEventType::Click => io::GuiEventKind::Click,
                GuiEventType::Close => io::GuiEventKind::Close,
                GuiEventType::Submit => io::GuiEventKind::Submit,
                GuiEventType::Change => io::GuiEventKind::Change,
            },
            values: self.values.iter().cloned().collect(),
        }
    }
}

impl Censor {
    #[must_use]
    pub fn from_protocol(modes: Option<&[io::CensorMode]>) -> Self {
        Self::from_modes(modes.unwrap_or_default().iter().map(|mode| match mode {
            io::CensorMode::Ip => CensorMode::Ip,
            io::CensorMode::Url => CensorMode::Url,
            io::CensorMode::Email => CensorMode::Email,
            io::CensorMode::Bank => CensorMode::Bank,
        }))
    }
}

impl std::fmt::Display for GameOpsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Archive(error) => write!(formatter, "the ops don't unzip: {error}"),
            Self::Json(error) => write!(formatter, "the ops aren't the game's JSON: {error}"),
        }
    }
}

impl std::error::Error for GameOpsError {}
