//! The page calls this view synchronously on its own thread: key handling and editor overlays cannot wait for a
//! worker's round trips.

use greybel_io_web::protocol::client::ApplyGuiOps;
use greyhack_script_window::{
    Appearance, Censor, GuiOp, Key, TextEngine, WindowAction, WindowHost, WindowSetup,
};
use typecast_binary::Binary;
use typecast_core::Codec;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;

/// Times are the page's clock in milliseconds.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct ScriptWindowView {
    host: WindowHost,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl ScriptWindowView {
    /// `censor` is the streaming modes as `{"ip":true,…}`; `setup` a `script-window.json`, else the bundle's.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new(censor: Option<String>, setup: Option<String>) -> Result<Self, String> {
        let censor = censor
            .map(|json| serde_json::from_str::<Censor>(&json))
            .transpose()
            .map_err(|error| format!("censor: {error}"))?
            .unwrap_or_default();
        let appearance = match setup {
            Some(json) => Appearance::new(
                WindowSetup::from_json(&json).map_err(|error| format!("setup: {error}"))?,
            ),
            None => Appearance::game(),
        };

        Ok(Self {
            host: WindowHost::new(appearance, censor),
        })
    }

    /// The ops of one flush as the game's JSON (`List<GuiOp>`).
    pub fn apply(&mut self, ops: &str, time: f64) -> Result<(), String> {
        let ops = GuiOp::parse(ops).map_err(|error| error.to_string())?;

        self.host
            .apply(&ops, Self::to_time(time))
            .map_err(|error| error.to_string())
    }

    /// The IO protocol's `ApplyGuiOps` message in its binary codec: the simulator's ops, with the censor that applies
    /// to them.
    pub fn apply_protocol(&mut self, message: &[u8], time: f64) -> Result<(), String> {
        let message: ApplyGuiOps =
            Binary::from_bytes(message).map_err(|error| format!("ApplyGuiOps: {error}"))?;

        self.host
            .apply_protocol(&message.ops, message.censor.as_deref(), Self::to_time(time))
            .map_err(|error| error.to_string())
    }

    /// The ops of `GuiOpsClientRpc` as the game sends them: zipped Newtonsoft JSON.
    pub fn apply_zip(&mut self, bytes: &[u8], time: f64) -> Result<(), String> {
        let ops = GuiOp::parse_zip(bytes).map_err(|error| error.to_string())?;

        self.host
            .apply(&ops, Self::to_time(time))
            .map_err(|error| error.to_string())
    }

    /// One frame; the events to send to the program, as a JSON list of the game's `{window, id, type, values}`.
    pub fn update(&mut self, time: f64) -> String {
        let events = self.host.update(Self::to_time(time));

        serde_json::to_string(&events).expect("events serialize")
    }

    /// One frame; the events to send to the program as the IO protocol's `GuiEvent` fields, a JSON list of
    /// `{window, id, kind, values}` with `kind` the `GuiEventKind` number.
    pub fn update_protocol(&mut self, time: f64) -> String {
        let events: Vec<serde_json::Value> = self
            .host
            .update(Self::to_time(time))
            .iter()
            .map(|event| {
                let event = event.to_protocol();

                serde_json::json!({
                    "window": event.window,
                    "id": event.id,
                    "kind": event.kind as u32,
                    "values": event.values,
                })
            })
            .collect();

        serde_json::to_string(&events).expect("events serialize")
    }

    /// When a queued event becomes due, for a page that only draws frames on change.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "Page times in milliseconds are far below f64's integer precision"
    )]
    pub fn next_event_time(&self) -> Option<f64> {
        self.host.next_event_time().map(|time| time as f64)
    }

    #[must_use]
    pub fn has_window(&self) -> bool {
        self.host.window().is_some()
    }

    #[must_use]
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = is_shown))]
    pub fn is_visible(&self) -> bool {
        self.host.window().is_some_and(|window| window.is_visible())
    }

    /// The open window's `DisplayList` as JSON: items, hit regions, focus chain, selection and editor.
    #[must_use]
    pub fn display_list(&self) -> Option<String> {
        self.host.window().map(|window| {
            serde_json::to_string(&window.display_list()).expect("a display list serializes")
        })
    }

    /// The `HitPart` under a point of the window, as JSON.
    #[must_use]
    pub fn hit_test(&self, x: f32, y: f32) -> Option<String> {
        self.host.window().map(|window| {
            serde_json::to_string(&window.describe(window.hit_test([x, y])))
                .expect("a hit part serializes")
        })
    }

    /// The focus chain's widget ids in Tab order, as JSON.
    #[must_use]
    pub fn focus_order(&self) -> String {
        let order = self
            .host
            .window()
            .map(|window| window.focus_order())
            .unwrap_or_default();

        serde_json::to_string(&order).expect("ids serialize")
    }

    /// The window drawn in software at `pixel_ratio`, as RGBA rows of `ceil(width × ratio)` pixels.
    #[must_use]
    pub fn paint(&self, pixel_ratio: f32) -> Option<Vec<u8>> {
        self.host
            .window()
            .map(|window| window.draw(pixel_ratio).rgba)
    }

    /// The page edits the edited field in its own native field: the display list and the paint omit that field's
    /// text, caret and selection.
    pub fn set_native_editor(&mut self, is_native: bool) {
        self.host.set_editor_native(is_native);
    }

    /// The font file of a TextMesh Pro font, such as `Rubik-Regular SDF`, for the native editor's `FontFace`.
    #[must_use]
    pub fn font_file(font: &str) -> Option<Vec<u8>> {
        TextEngine::font_file(font).map(<[u8]>::to_vec)
    }

    /// A `KeyboardEvent.key`; keys the window doesn't read are ignored.
    pub fn key_down(&mut self, key: &str, is_shift: bool) {
        if let Some(key) = Self::parse_key(key) {
            self.host.key_down(key, is_shift);
        }
    }

    pub fn type_text(&mut self, text: &str) {
        self.host.type_text(text);
    }

    pub fn set_input_text(&mut self, id: &str, text: &str) -> Result<(), String> {
        self.host
            .set_input_text(id, text)
            .map_err(|refusal| refusal.to_string())
    }

    pub fn pointer_move(&mut self, x: f32, y: f32) {
        self.host.pointer_move([x, y]);
    }

    pub fn pointer_exit(&mut self) {
        self.host.pointer_exit();
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) {
        self.host.pointer_down([x, y]);
    }

    pub fn pointer_up(&mut self, x: f32, y: f32) {
        self.host.pointer_up([x, y]);
    }

    pub fn wheel(&mut self, x: f32, y: f32, notches: f32) {
        self.host.wheel([x, y], notches);
    }

    pub fn set_focus(&mut self, has_focus: bool) {
        self.host.set_focus(has_focus);
    }

    /// A player action as JSON (`WindowAction`), refused as a player would be.
    pub fn perform(&mut self, action: &str) -> Result<(), String> {
        let action: WindowAction =
            serde_json::from_str(action).map_err(|error| error.to_string())?;

        self.host
            .perform(&action)
            .map_err(|refusal| refusal.to_string())
    }

    /// The window's close button: `close` is among the next update's events.
    pub fn close(&mut self) {
        self.host.close_by_player();
    }

    /// The page closed with the window open; no event.
    pub fn dispose(&mut self) {
        self.host.close_by_page();
    }

    #[must_use]
    pub fn dump(&self) -> String {
        self.host.dump()
    }

    /// The open window's `values` as `SendToScript` would send them now, as a JSON object; for a page that sends
    /// `close` itself after its window is gone.
    #[must_use]
    pub fn values(&self) -> Option<String> {
        self.host.window().map(|window| {
            let values: serde_json::Map<String, serde_json::Value> = window
                .widgets()
                .filter_map(|widget| {
                    widget
                        .value()
                        .map(|value| (widget.id().to_owned(), value.into()))
                })
                .collect();

            serde_json::to_string(&values).expect("values serialize")
        })
    }

    fn parse_key(key: &str) -> Option<Key> {
        Some(match key {
            "Tab" => Key::Tab,
            "Enter" => Key::Enter,
            " " | "Spacebar" => Key::Space,
            "Escape" | "Esc" => Key::Escape,
            "ArrowLeft" | "Left" => Key::Left,
            "ArrowRight" | "Right" => Key::Right,
            "ArrowUp" | "Up" => Key::Up,
            "ArrowDown" | "Down" => Key::Down,
            "Backspace" => Key::Backspace,
            "Delete" | "Del" => Key::Delete,
            "Home" => Key::Home,
            "End" => Key::End,
            _ => return None,
        })
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Page times are non-negative milliseconds"
    )]
    fn to_time(time: f64) -> u64 {
        if time.is_finite() {
            time.max(0.0) as u64
        } else {
            0
        }
    }
}
