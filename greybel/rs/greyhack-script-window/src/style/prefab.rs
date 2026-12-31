use serde::Deserialize;
use serde_json::{Map, Value};

/// A GameObject of a prefab: its `RectTransform`, its components as the extractor wrote them and its children.
#[derive(Debug, Clone, Deserialize)]
pub struct PrefabNode {
    pub name: String,
    #[serde(default = "PrefabNode::default_active")]
    pub active: bool,
    pub rect: PrefabRect,
    #[serde(default)]
    pub components: Map<String, Value>,
    #[serde(default)]
    pub children: Vec<PrefabNode>,
}

/// A `RectTransform`: anchors as shares of the parent from its bottom left corner, y up.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrefabRect {
    pub anchor_min: [f32; 2],
    pub anchor_max: [f32; 2],
    pub anchored_position: [f32; 2],
    pub size_delta: [f32; 2],
    pub pivot: [f32; 2],
}

impl PrefabNode {
    const fn default_active() -> bool {
        true
    }

    /// The node at a `/`-separated path of child names below this one; the empty path is this node.
    #[must_use]
    pub fn find(&self, path: &str) -> Option<&Self> {
        path.split('/')
            .filter(|name| !name.is_empty())
            .try_fold(self, |node, name| {
                node.children.iter().find(|child| child.name == name)
            })
    }

    #[must_use]
    pub fn component(&self, name: &str) -> Option<&Map<String, Value>> {
        self.components.get(name).and_then(Value::as_object)
    }
}
