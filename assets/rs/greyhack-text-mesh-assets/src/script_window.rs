/// The game's `ScriptWindow` dialog and widget prefabs as measured numbers: layout, text and selectable settings, the
/// theme with what each key colours, sprite measurements and font face metrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptWindowStyle;

impl ScriptWindowStyle {
    #[must_use]
    pub fn game_setup() -> &'static str {
        crate::bundle::text("script-window.json")
    }
}
