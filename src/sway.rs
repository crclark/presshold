use serde::Deserialize;
use std::process::Command;

#[derive(Clone, Copy, Deserialize)]
struct Rect {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

#[derive(Deserialize)]
struct Node {
    name: Option<String>,
    rect: Rect,
    focused: bool,
    #[serde(default)]
    nodes: Vec<Node>,
    #[serde(default)]
    floating_nodes: Vec<Node>,
}

impl Node {
    fn focused_node(&self) -> Option<&Node> {
        if self.focused {
            return Some(self);
        }
        self.nodes
            .iter()
            .chain(&self.floating_nodes)
            .find_map(Node::focused_node)
    }
}

pub struct FocusedWindow {
    pub output_name: String,
    window: Rect,
    output: Rect,
}

impl FocusedWindow {
    pub fn popup_margins(&self, width: i32, height: i32) -> (i32, i32) {
        // Sway rectangles use global logical coordinates. Layer-shell margins
        // start at the selected output's origin.
        let x = self.window.x - self.output.x + (self.window.width - width) / 2;
        let y = self.window.y - self.output.y + 16;
        (
            x.clamp(0, (self.output.width - width).max(0)),
            y.clamp(0, (self.output.height - height).max(0)),
        )
    }
}

pub fn focused_window() -> Option<FocusedWindow> {
    std::env::var_os("SWAYSOCK")?;
    let reply = Command::new("swaymsg")
        .args(["-r", "-t", "get_tree"])
        .output()
        .ok()?;
    if !reply.status.success() {
        return None;
    }
    focused_window_from_tree(&reply.stdout)
}

fn focused_window_from_tree(json: &[u8]) -> Option<FocusedWindow> {
    let root: Node = serde_json::from_slice(json).ok()?;
    root.nodes.into_iter().find_map(|output| {
        let name = output.name.as_ref()?;
        if name == "__i3" {
            return None;
        }
        let window = output.focused_node()?.rect;
        Some(FocusedWindow {
            output_name: name.clone(),
            window,
            output: output.rect,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::focused_window_from_tree;

    #[test]
    fn anchors_to_focused_floating_window_in_output_coordinates() {
        let tree = br#"{
            "focused": false,
            "rect": {"x": -1280, "y": 0, "width": 3200, "height": 1080},
            "nodes": [{
                "name": "DP-1",
                "focused": false,
                "rect": {"x": -1280, "y": 240, "width": 1280, "height": 800},
                "nodes": [{
                    "name": "2",
                    "focused": false,
                    "rect": {"x": -1280, "y": 240, "width": 1280, "height": 800},
                    "floating_nodes": [{
                        "focused": true,
                        "rect": {"x": -1180, "y": 540, "width": 640, "height": 360}
                    }]
                }]
            }]
        }"#;

        let window = focused_window_from_tree(tree).expect("focused window");
        assert_eq!(window.output_name, "DP-1");
        assert_eq!(window.popup_margins(400, 80), (220, 316));
    }
}
