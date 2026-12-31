use serde_json::Value;

use crate::style::WindowSetup;

pub(crate) struct DialogPathTable {
    pub(crate) title: Option<String>,
    pub(crate) title_text: Option<String>,
    pub(crate) close: Option<String>,
    pub(crate) minimize: Option<String>,
    pub(crate) maximize: Option<String>,
}

impl WindowSetup {
    pub(crate) fn read_dialog_paths(window: &crate::style::PrefabNode) -> DialogPathTable {
        let read = |field: &str| {
            window
                .component("uDialog")
                .and_then(|dialog| dialog.get(field))
                .and_then(Value::as_str)
                .map(|path| path.split('#').next().unwrap_or_default().to_owned())
        };

        DialogPathTable {
            title: read("GO_Title"),
            title_text: read("GO_TitleText"),
            close: read("GO_TitleCloseButton"),
            minimize: read("GO_TitleMinimizeButton"),
            maximize: read("GO_TitleMaximizeButton"),
        }
    }
}
