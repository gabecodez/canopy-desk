use anyhow::{bail, Result};
use device_query::{DeviceQuery, DeviceState, Keycode};
use enigo::{Axis, Button, Coordinate, Direction, Enigo, Key, Keyboard, Mouse};
use serde_json::Value;
use std::time::Instant;

pub const DEFAULT_TALK: &str = if cfg!(target_os = "macos") {
    "Right Option"
} else {
    "Right Ctrl"
};
pub const BUTTONS: &[&str] = &[
    "Right Ctrl",
    #[cfg(target_os = "macos")]
    "Right Option",
    "F8",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F11",
    "F12",
    "F13",
    "F14",
    "F15",
    "F16",
    "F17",
    "F18",
    "F19",
    "F20",
    "Right Shift",
    "Middle mouse",
    #[cfg(any(windows, target_os = "linux"))]
    "Mouse side 1",
    #[cfg(any(windows, target_os = "linux"))]
    "Mouse side 2",
];
#[derive(Default, Clone, Copy)]
pub struct Keys {
    pub talk: bool,
    pub approve: bool,
    pub stop: bool,
}
// Don't interpret the modifier in a shortcut as a request to listen.
#[derive(Default)]
pub struct Modifier {
    since: Option<Instant>,
    chord: bool,
}
impl Modifier {
    fn update(&mut self, down: bool, alone: bool, now: Instant) -> bool {
        if !down {
            *self = Self::default();
            return false;
        }
        self.chord |= !alone;
        !self.chord
            && now
                .duration_since(*self.since.get_or_insert(now))
                .as_millis()
                >= 160
    }
}
pub fn poll(
    device: &DeviceState,
    name: &str,
    function_keys: bool,
    modifier: &mut Modifier,
) -> Keys {
    let keys = device.get_keys();
    let talk = match name {
        "Middle mouse" => device
            .get_mouse()
            .button_pressed
            .get(if cfg!(target_os = "linux") { 2 } else { 3 })
            .copied()
            .unwrap_or(false),
        #[cfg(windows)]
        "Mouse side 1" | "Mouse side 2" => {
            device.get_mouse().button_pressed[if name.ends_with('1') { 4 } else { 5 }]
        }
        #[cfg(target_os = "linux")]
        "Mouse side 1" | "Mouse side 2" => side_button(if name.ends_with('1') { 8 } else { 9 }),
        "Right Ctrl" => modifier.update(
            keys.contains(&Keycode::RControl),
            keys.len() == 1,
            Instant::now(),
        ),
        "Right Option" => modifier.update(
            keys.contains(&Keycode::ROption),
            keys.len() == 1,
            Instant::now(),
        ),
        "Right Shift" => modifier.update(
            keys.contains(&Keycode::RShift),
            keys.len() == 1,
            Instant::now(),
        ),
        _ => name.parse::<Keycode>().is_ok_and(|key| keys.contains(&key)),
    };
    Keys {
        talk,
        approve: if function_keys {
            keys.len() == 1 && keys.contains(&Keycode::F9)
        } else {
            keys.len() == 2 && keys.contains(&Keycode::LControl) && keys.contains(&Keycode::Space)
        },
        stop: keys.contains(&Keycode::Escape) || (function_keys && keys.contains(&Keycode::F10)),
    }
}
#[cfg(target_os = "linux")]
fn side_button(button: usize) -> bool {
    use x11rb::{connection::Connection, protocol::xinput::ConnectionExt};
    thread_local! {static CONN:Option<(x11rb::rust_connection::RustConnection,usize)>=x11rb::connect(None).ok();}
    CONN.with(|conn| {
        let Some((c, idx)) = conn else {
            return false;
        };
        let root = c.setup().roots[*idx].root;
        // XIAllMasterDevices is not valid for QueryPointer. Ask for the client pointer.
        let Some(device) = c
            .xinput_xi_get_client_pointer(root)
            .ok()
            .and_then(|r| r.reply().ok())
        else {
            return false;
        };
        c.xinput_xi_query_pointer(root, device.deviceid)
            .ok()
            .and_then(|r| r.reply().ok())
            .is_some_and(|r| {
                r.buttons
                    .first()
                    .is_some_and(|bits| bits & (1 << button) != 0)
            })
    })
}

pub struct Glide {
    pub from: (i32, i32),
    pub to: (i32, i32),
    pub start: Instant,
    pub click: Option<String>,
    pub animate: bool,
    pub background: Option<crate::ripple::Ripple>,
}
impl Glide {
    pub fn point(&self) -> ((i32, i32), bool) {
        let dx = (self.to.0 - self.from.0) as f32;
        let dy = (self.to.1 - self.from.1) as f32;
        let duration = (0.30 + dx.hypot(dy) / 3800.).min(0.72);
        let t = if self.animate {
            (self.start.elapsed().as_secs_f32() / duration).min(1.)
        } else {
            1.
        };
        let ease = t * t * t * (10. + t * (-15. + 6. * t));
        (
            (
                self.from.0 + (dx * ease).round() as i32,
                self.from.1 + (dy * ease).round() as i32,
            ),
            !self.animate || self.start.elapsed().as_secs_f32() >= duration + 0.065,
        )
    }
}

pub fn move_to(input: &mut Enigo, p: (i32, i32)) -> Result<()> {
    input.move_mouse(p.0, p.1, Coordinate::Abs)?;
    Ok(())
}
pub fn click(input: &mut Enigo, a: &str) -> Result<()> {
    let button = if a == "right click" {
        Button::Right
    } else {
        Button::Left
    };
    input.button(button, Direction::Click)?;
    if a == "double click" {
        input.button(button, Direction::Click)?;
    }
    Ok(())
}
pub fn execute(input: &mut Enigo, step: &Value) -> Result<()> {
    use Direction::*;
    let action = step["action"].as_str().unwrap_or("");
    let value = step["value"].as_str().unwrap_or("");
    match action {
        "wait" | "move" => (),
        "click" | "right click" | "double click" => click(input, action)?,
        "scroll up" | "scroll down" => input.scroll(
            (if action == "scroll up" { -4 } else { 4 })
                * step["count"].as_i64().unwrap_or(1) as i32,
            Axis::Vertical,
        )?,
        "type" => input.text(value)?,
        "key" => {
            let modifier = if cfg!(target_os = "macos") {
                Key::Meta
            } else {
                Key::Control
            };
            let shortcut = match value {
                "copy" => 'c',
                "cut" => 'x',
                "paste" => 'v',
                "undo" => 'z',
                "save" => 's',
                "find" => 'f',
                "refresh" => 'r',
                "select all" => 'a',
                "new tab" => 't',
                "address bar" => 'l',
                "bold" => 'b',
                "italic" => 'i',
                "underline" => 'u',
                "new window" => 'n',
                "print" => 'p',
                "redo" if cfg!(windows) => 'y',
                "redo" => 'z',
                "reopen tab" => 't',
                "downloads" => {
                    if cfg!(target_os = "macos") {
                        'l'
                    } else {
                        'j'
                    }
                }
                "history" => {
                    if cfg!(target_os = "macos") {
                        'y'
                    } else {
                        'h'
                    }
                }
                "zoom in" => '=',
                "zoom out" => '-',
                "reset zoom" => '0',
                _ => '\0',
            };
            let (modkey, key) = match value {
                "back" if cfg!(target_os = "macos") => (Some(modifier), Key::Unicode('[')),
                "forward" if cfg!(target_os = "macos") => (Some(modifier), Key::Unicode(']')),
                "back" => (Some(Key::Alt), Key::LeftArrow),
                "forward" => (Some(Key::Alt), Key::RightArrow),
                "next tab" | "previous tab" => (Some(Key::Control), Key::Tab),
                "switch window" => (Some(Key::Alt), Key::Tab),
                _ if shortcut != '\0' => (Some(modifier), Key::Unicode(shortcut)),
                _ => (
                    None,
                    match value {
                        "enter" => Key::Return,
                        "tab" => Key::Tab,
                        "space" => Key::Space,
                        "escape" => Key::Escape,
                        "backspace" => Key::Backspace,
                        "up" => Key::UpArrow,
                        "down" => Key::DownArrow,
                        "left" => Key::LeftArrow,
                        "right" => Key::RightArrow,
                        "home" => Key::Home,
                        "end" => Key::End,
                        _ => bail!("Unsupported shortcut"),
                    },
                ),
            };
            if let Some(k) = modkey {
                input.key(k, Press)?;
            }
            let shift = matches!(value, "previous tab" | "reopen tab")
                || (value == "redo" && !cfg!(windows))
                || (value == "downloads" && cfg!(target_os = "macos"));
            let result = if shift {
                input.key(Key::Shift, Press).and_then(|_| {
                    let result = input.key(key, Click);
                    result.and(input.key(Key::Shift, Release))
                })
            } else {
                input.key(key, Click)
            };
            if let Some(k) = modkey {
                input.key(k, Release)?;
            }
            result?;
        }
        _ => bail!("Unsupported action"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typing_shortcut_cannot_rearm_modifier_until_release() {
        let mut key = Modifier::default();
        let now = Instant::now();
        let later = now + std::time::Duration::from_millis(200);
        assert!(!key.update(true, true, now));
        assert!(!key.update(true, false, now));
        assert!(!key.update(true, true, later));
        assert!(!key.update(false, true, later));
        assert!(!key.update(true, true, later));
        assert!(key.update(true, true, later + std::time::Duration::from_millis(200)));
    }
}
