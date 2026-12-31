use std::fmt::Write;

use crate::client::PageOutcome;
use crate::host::WindowHost;
use crate::model::{CloseCause, GuiWidgetType, NodeId, ScriptWindow, Widget};
use crate::text::TextEngine;

impl ScriptWindow {
    #[must_use]
    pub fn dump(&self) -> String {
        let mut text = format!(
            "window {} {} {}×{}",
            self.window,
            Self::quote(&self.title),
            self.width,
            self.height
        );

        match self.show_time {
            Some(time) => {
                let _ = write!(text, " shown at {}", Self::seconds(time));
            }
            None => text.push_str(" not shown"),
        }

        if let Some((time, cause)) = self.closure {
            let cause = match cause {
                CloseCause::Program => "by the program",
                CloseCause::Player => "by the player",
                CloseCause::Replacement => "by a new window",
                CloseCause::Page => "by the page",
            };
            let _ = write!(text, ", closed at {} {cause}", Self::seconds(time));
        }

        let _ = writeln!(text, " (program {})", self.program);

        for (node, depth) in self.tree_order() {
            text.push_str(&"  ".repeat(depth + 1));
            text.push_str(&self.describe_widget(&self.nodes[node]));
            text.push('\n');
        }

        let events: Vec<String> = self
            .events
            .log()
            .iter()
            .map(|event| {
                let outcome = match event.outcome {
                    PageOutcome::Queue => "queued",
                    PageOutcome::Send { .. } => "sent",
                    PageOutcome::Duplicate => "dropped (same as the queued event)",
                    PageOutcome::Full => "dropped (16 events queued)",
                    PageOutcome::Clear => "dropped (the window closed)",
                };
                let id = event
                    .id
                    .as_deref()
                    .map_or_else(String::new, |id| format!(" {id}"));

                format!(
                    "{} {}{id} → {outcome}",
                    Self::seconds(event.time),
                    event.kind.name()
                )
            })
            .collect();
        let _ = writeln!(
            text,
            "page events:    {}",
            if events.is_empty() {
                "none".to_owned()
            } else {
                events.join(" · ")
            }
        );

        text
    }

    /// The text a player sees in the window without rich-text tags, one line per part: the title, then in tree order
    /// each visible widget's text, its items (a dropdown's chosen one) and a field's value; password fields show none.
    #[must_use]
    pub fn visible_text(&self) -> String {
        let mut lines = vec![self.title.clone()];

        for (node, _) in self.tree_order() {
            if !self.is_active_in_hierarchy(node) {
                continue;
            }

            let widget = &self.nodes[node];

            match widget.kind {
                kind if kind.has_label() => lines.push(TextEngine::to_plain_text(&widget.text)),
                GuiWidgetType::Input | GuiWidgetType::TextArea => lines.push(widget.input.clone()),
                GuiWidgetType::Dropdown => lines.extend(
                    usize::try_from(widget.option)
                        .ok()
                        .and_then(|option| widget.items.get(option))
                        .map(|item| TextEngine::to_plain_text(item)),
                ),
                GuiWidgetType::List => lines.extend(
                    widget
                        .items
                        .iter()
                        .map(|item| TextEngine::to_plain_text(item)),
                ),
                _ => {}
            }
        }

        lines.join("\n")
    }

    fn describe_widget(&self, widget: &Widget) -> String {
        let mut parts = vec![format!("{:<9} {:<9}", widget.kind.name(), widget.id)];

        if widget.kind.has_label() {
            parts.push(Self::quote(&widget.text));
        }

        if matches!(widget.kind, GuiWidgetType::Dropdown | GuiWidgetType::List) {
            parts.push(format!(
                "[{}]",
                widget
                    .items
                    .iter()
                    .map(|item| Self::quote(item))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }

        match widget.kind {
            kind if kind.has_input() => parts.push(format!("value {}", Self::quote(&widget.input))),
            GuiWidgetType::Progress => parts.push(format!("value {}", widget.progress)),
            _ => {
                if let Some(value) = widget.value() {
                    parts.push(format!("value {value}"));
                }
            }
        }

        if let Some(color) = Self::find_color(widget) {
            parts.push(format!("color {color}"));
        }

        if !widget.is_active {
            parts.push("hidden".to_owned());
        }

        if !widget.is_interactable {
            parts.push("disabled".to_owned());
        }

        if self
            .edit
            .as_ref()
            .is_some_and(|edit| self.nodes[edit.node].id == widget.id)
        {
            parts.push("editing".to_owned());
        }

        parts.join("  ").trim_end().to_owned()
    }

    /// Every widget in the hierarchy, hidden ones too, depth first, with its depth.
    pub(crate) fn tree_order(&self) -> Vec<(NodeId, usize)> {
        let mut order = Vec::new();
        let mut stack: Vec<(NodeId, usize)> =
            self.roots.iter().rev().map(|&root| (root, 0)).collect();

        while let Some((node, depth)) = stack.pop() {
            if self.nodes[node].is_absent {
                continue;
            }

            order.push((node, depth));
            stack.extend(
                self.nodes[node]
                    .children
                    .iter()
                    .rev()
                    .map(|&child| (child, depth + 1)),
            );
        }

        order
    }

    pub(crate) fn find_color(widget: &Widget) -> Option<String> {
        let color = widget.background.or(widget.fill).or(widget.focus_color)?;

        Some(format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b))
    }

    fn quote(text: &str) -> String {
        serde_json::to_string(text).expect("a string serializes")
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Run times in milliseconds are far below f64's integer precision"
    )]
    /// Milliseconds as the dumps write them, such as `1.25 s`.
    #[must_use]
    pub fn seconds(time: u64) -> String {
        format!("{:.2} s", time as f64 / 1000.0)
    }
}

impl WindowHost {
    /// Every window's dump, oldest first.
    #[must_use]
    pub fn dump(&self) -> String {
        self.history()
            .map(ScriptWindow::dump)
            .collect::<Vec<_>>()
            .join("\n")
    }
}
