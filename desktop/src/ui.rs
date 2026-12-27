use super::*;
use egui::{pos2, vec2, Align2, Color32 as Color, FontId, Rect, RichText, Sense, Stroke, Ui, Vec2};
#[cfg(target_os = "linux")]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub const COMPACT: Vec2 = vec2(342., 82.);
const INK: Color = Color::from_rgb(13, 54, 49);
const DIM: Color = Color::from_rgb(66, 101, 98);
const FOAM: Color = Color::from_rgb(225, 241, 235);
const MINT: Color = Color::from_rgb(169, 246, 179);
const MILK: Color = Color::from_rgb(249, 253, 248);

// Two narrow reflections leave the middle clear for the label. Use the same
// geometry for round icon buttons and pills, without a continuous animation.
fn water(p: &egui::Painter, rect: Rect, response: &egui::Response) {
    let rect = rect.shrink(1.);
    let radius = rect.height().min(rect.width()) * 0.5;
    let pressed = response.is_pointer_button_down_on();
    let alpha = if pressed {
        0.52
    } else if response.hovered() {
        1.25
    } else {
        1.
    };
    let mut mesh = egui::Mesh::default();
    for (y, tint) in [
        (0.01, Color::from_rgba_premultiplied(82, 82, 82, 82)),
        (0.06, Color::from_rgba_premultiplied(43, 43, 43, 43)),
        (0.27, Color::TRANSPARENT),
        (0.73, Color::TRANSPARENT),
        (0.88, Color::from_black_alpha(13)),
        (0.98, Color::from_rgba_premultiplied(24, 53, 46, 57)),
    ] {
        let inset = radius
            - (radius * radius - (rect.height() * (y - 0.5_f32)).powi(2))
                .max(0.)
                .sqrt();
        const COLUMNS: u32 = 9;
        for column in 0..COLUMNS {
            let t = column as f32 / (COLUMNS - 1) as f32;
            let edge = (2. * t - 1.).powi(2);
            let x = rect.left() + inset + t * (rect.width() - 2. * inset);
            let v = y + (0.5 - y) * edge * 0.17;
            let i = mesh.vertices.len() as u32;
            mesh.colored_vertex(
                pos2(x, rect.top() + rect.height() * v),
                tint.gamma_multiply(alpha * (1. - edge * 0.72)),
            );
            if i >= COLUMNS && column > 0 {
                mesh.add_triangle(i - COLUMNS - 1, i - COLUMNS, i - 1);
                mesh.add_triangle(i - 1, i - COLUMNS, i);
            }
        }
    }
    p.add(mesh);
    let center = rect.left_center() + vec2(radius, 0.);
    let glint = (0..=6)
        .map(|i| center + Vec2::angled(3.87 + i as f32 * 0.095) * (radius - 2.))
        .collect();
    p.add(egui::Shape::line(
        glint,
        (
            1.3,
            Color::from_rgba_premultiplied(94, 94, 94, 94).gamma_multiply(alpha),
        ),
    ));
}

fn pill(ui: &mut Ui, name: &str, dark: bool) -> egui::Response {
    let response = ui.add(
        egui::Button::new(RichText::new(name).size(14.).strong().color(if dark {
            MILK
        } else {
            INK
        }))
        .fill(if dark { INK } else { FOAM })
        .stroke(Stroke::NONE)
        .corner_radius(19)
        .min_size(vec2(64., 35.)),
    );
    if ui.is_rect_visible(response.rect) && response.enabled() {
        water(ui.painter(), response.rect, &response);
    }
    response
}
fn cut(s: &str, n: usize) -> String {
    let mut chars = s.chars();
    let mut short = chars.by_ref().take(n).collect::<String>();
    if chars.next().is_some() {
        short.push('…');
    }
    short
}
fn pointer_friend(
    ui: &mut Ui,
    rect: Rect,
    active: bool,
    speaking: bool,
    level: f32,
    motion: bool,
) -> bool {
    let button = ui.interact(rect, ui.id().with("listen"), Sense::click());
    let t = ui.input(|i| i.time as f32);
    let hover = button.hovered();
    let p = ui.painter();
    let center = rect.center();
    let pulse = if motion && active {
        (t * 5.).sin() * 1.5 + level * 2.
    } else {
        0.
    };
    let radius = rect.height() / 2. - 4. + if hover { 1.5 } else { 0. };
    if active || hover {
        p.circle_filled(center, radius + 3. + pulse, Color::from_rgb(137, 229, 185));
    }
    p.circle_filled(center, radius, INK);
    p.circle_stroke(center, radius - 1., (1., Color::from_rgb(62, 118, 103)));
    p.circle_filled(
        center + vec2(-4., -5.),
        radius - 7.,
        Color::from_rgb(27, 75, 65),
    );
    let bob = if motion && (active || speaking || hover) {
        1.4 * (t * 7.).sin()
    } else {
        0.
    };
    // Use the same seven points as the website cursor. Draw the head
    // and tail separately because the complete silhouette is concave.
    let at = |x: f32, y: f32| center + vec2((x - 26.) * 0.84, (y - 28.) * 0.84 + bob);
    let fill = if active {
        Color::from_rgb(255, 214, 135)
    } else {
        Color::from_rgb(189, 246, 173)
    };
    let head = vec![
        at(6., 6.),
        at(46., 24.),
        at(29., 29.),
        at(19., 34.),
        at(9., 46.),
    ];
    let tail = vec![at(28., 27.), at(38., 45.), at(28., 51.), at(18., 32.)];
    for shape in [head, tail] {
        p.add(egui::Shape::convex_polygon(shape, fill, (1.2, fill)));
    }
    for (x, y) in [(14., 21.5), (21., 23.5)] {
        let eye = at(x, y);
        if motion && t % 4.3 < 0.12 {
            p.line_segment([eye - vec2(1., 0.), eye + vec2(1., 0.)], (1.6, INK));
        } else {
            p.rect_filled(Rect::from_center_size(eye, vec2(2.6, 5.)), 2, INK);
        }
    }
    if speaking {
        p.rect_filled(
            Rect::from_center_size(at(17., 29.), vec2(4., 1.8 + level * 3.)),
            2,
            INK,
        );
    }
    button
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if active {
            "Stop listening"
        } else {
            "Listen continuously until clicked again or F10"
        })
        .clicked()
}
#[derive(Default)]
pub(super) struct PanelLayout {
    requested: Vec2,
    target: Option<(i32, i32)>,
    actual: Vec2,
    scale: f32,
    passthrough: bool,
    retry_at: Option<Instant>,
    pin_at: Option<Instant>,
}

fn panel_size(page: Page, screen: Vec2) -> Vec2 {
    let room = (screen - vec2(16., 32.)).max(vec2(1., 1.));
    let wanted = match page {
        Page::Bubble => COMPACT,
        Page::Desk => vec2(428., 410.),
        Page::Settings => vec2(428., 635.),
        Page::Review => vec2(448., 330.),
    };
    wanted.min(room)
}

fn panel_origin(anchor: egui::Pos2, size: Vec2, screen: Vec2) -> egui::Pos2 {
    pos2(
        (anchor.x - size.x).clamp(0., (screen.x - size.x).max(0.)),
        anchor.y.clamp(0., (screen.y - size.y - 12.).max(0.)),
    )
}

// Keep the target marker outside the review panel whenever there is room.
fn avoid_target(mut rect: Rect, screen: Vec2, point: egui::Pos2) -> Rect {
    if !rect.expand(26.).contains(point) {
        return rect;
    }
    let left = point.x - 34.;
    let right = screen.x - point.x - 34.;
    if left.max(right) >= 355. {
        let width = rect.width().min(left.max(right));
        let x = if left > right {
            8.
        } else {
            screen.x - width - 8.
        };
        rect.min.x = x;
        rect.max.x = x + width;
    } else {
        let above = point.y - 38.;
        let below = screen.y - point.y - 38.;
        if above.max(below) >= 250. {
            let h = rect.height().min(above.max(below));
            let y = if above > below {
                12.
            } else {
                screen.y - h - 12.
            };
            rect.min.y = y;
            rect.max.y = y + h;
        }
    }
    rect
}

impl Desk {
    fn layout_window(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let screen = ctx.input(|i| i.viewport().monitor_size.unwrap_or(vec2(1280., 800.)));
        let current = ctx.input(|i| i.viewport().outer_rect);
        let actual = ctx.input(|i| i.screen_rect().size());
        let scale = ctx.pixels_per_point();
        let size = panel_size(self.page, screen);
        let anchor = pos2(
            self.prefs["x"]
                .as_f64()
                .map_or(screen.x - 24., |x| x as f32 + COMPACT.x),
            self.prefs["y"].as_f64().unwrap_or(42.) as f32,
        );
        let mut panel = Rect::from_min_size(panel_origin(anchor, size, screen), size);
        let target = self.review_target();
        if let Some((x, y)) = target {
            let factor = if cfg!(target_os = "macos") { 1. } else { scale };
            panel = avoid_target(panel, screen, pos2(x as f32 / factor, y as f32 / factor));
        }
        let size = panel.size();
        let now = Instant::now();
        let passthrough = self.capturing || !self.queue.is_empty() || self.glide.is_some();
        let changed = self.previous != Some(self.page)
            || target != self.layout.target
            || self.layout.requested != size
            || self.layout.scale != scale;
        let resized = self.layout.actual != actual;
        let transition =
            self.capturing != self.transparent || self.layout.passthrough != passthrough;

        // Muffin can discard a pre-map ABOVE request. Reassert it after mapping
        // and across focus changes without activating the panel.
        if changed || transition || self.layout.pin_at.is_none_or(|t| now >= t) {
            ctx.send_viewport_cmd(View::WindowLevel(egui::WindowLevel::AlwaysOnTop));
            self.layout.pin_at = Some(later(if changed { 150 } else { 1800 }));
        }

        // Native resizing is asynchronous. Keep the launcher's right edge
        // fixed and retry if the WM leaves the old compact size in place.
        let mismatch = (actual - size).abs().max_elem() > 1.;
        if changed || (mismatch && self.layout.retry_at.is_none_or(|t| now >= t) && !self.dragging)
        {
            let origin = panel.min;
            ctx.send_viewport_cmd(View::InnerSize(size));
            ctx.send_viewport_cmd(View::OuterPosition(origin));
            self.layout.retry_at = Some(later(350));
            ctx.request_repaint();
        }
        if changed || transition || resized {
            self.transparent = self.capturing;
            #[cfg(not(target_os = "linux"))]
            ctx.send_viewport_cmd(View::MousePassthrough(passthrough));
            #[cfg(target_os = "linux")]
            if let Ok(handle) = frame.window_handle() {
                let id = match handle.as_raw() {
                    RawWindowHandle::Xlib(x) => x.window as u32,
                    RawWindowHandle::Xcb(x) => x.window.get(),
                    _ => 0,
                };
                // Apply the shape to the delivered native size. Recompute it on
                // every resize, including changes in scale and screen bounds.
                let radius: f32 = if self.page == Page::Bubble { 40. } else { 28. };
                let _ = overlay::clip(
                    id,
                    if self.transparent {
                        0
                    } else {
                        (actual.x * scale).round() as _
                    },
                    (actual.y * scale).round() as _,
                    (radius.min(actual.min_elem() / 2.) * scale).floor() as _,
                    passthrough,
                    !passthrough && matches!(self.page, Page::Desk | Page::Settings),
                    self.focus_entry && self.page == Page::Desk,
                );
            }
            let _ = frame;
            self.previous = Some(self.page);
            self.layout.requested = size;
            self.layout.target = target;
            self.layout.actual = actual;
            self.layout.scale = scale;
            self.layout.passthrough = passthrough;
            ctx.request_repaint();
        }
        if self.dragging && !ctx.input(|i| i.pointer.primary_down()) {
            if let Some(r) = current {
                self.prefs["x"] = json!(r.right() - COMPACT.x);
                self.prefs["y"] = json!(r.top());
                self.persist();
            }
            self.dragging = false;
        }
    }
    fn header(&mut self, ui: &mut Ui, compact: bool) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 66.), Sense::hover());
        let active = self.mic != Mic::Off || (self.continuous && self.available());
        let t = ui.input(|i| i.time as f32);
        let level = if self.motion() {
            self.audio.control.level.load(Relaxed) as f32 / 100.
        } else {
            0.3
        };
        let face = Rect::from_center_size(r.right_center() - vec2(33., 0.), Vec2::splat(64.));
        if let Some(origin) = ui.input(|i| i.viewport().inner_rect.map(|r| r.min)) {
            let tip = origin + face.center().to_vec2() - vec2(16.8, 18.5);
            let scale = if cfg!(target_os = "macos") {
                1.
            } else {
                ui.ctx().pixels_per_point()
            };
            self.mascot_tip = Some((
                (tip.x * scale).round() as i32,
                (tip.y * scale).round() as i32,
            ));
        }
        let label = if self.page == Page::Review {
            "Approve request".into()
        } else if self.busy {
            "Working…".into()
        } else if self.speaking {
            "Speaking".into()
        } else if self.mic == Mic::Opening {
            "Opening mic…".into()
        } else if self.mic == Mic::Finishing {
            "Processing…".into()
        } else if active {
            "Listening".into()
        } else if compact {
            format!(
                "{} {}",
                if self.prefs["activation"] == "tap" || self.prefs["activation"] == "continuous" {
                    "Tap"
                } else {
                    "Hold"
                },
                self.button()
            )
        } else {
            "Canopy Desk".into()
        };
        let p = ui.painter();
        let x = r.left() + 12.;
        let y = r.center().y;
        let drag = Rect::from_min_max(
            r.min,
            pos2(face.left() - if compact { 83. } else { 43. }, r.bottom()),
        );
        let handle = ui
            .interact(drag, ui.id().with("handle"), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::Grab);
        if handle.drag_started() {
            self.dragging = true;
            ui.ctx().send_viewport_cmd(View::StartDrag);
        }
        for i in 0..5 {
            let amp = if active || self.speaking {
                if self.motion() {
                    3. + (level * 10. + 2.) * (t * 12. + i as f32).sin().abs()
                } else {
                    5.
                }
            } else {
                [3., 7., 11., 6., 3.][i]
            };
            let a = pos2(x + 5. * i as f32, y);
            p.rect_filled(
                Rect::from_center_size(a, vec2(3.3, amp * 2.)),
                2,
                if active {
                    Color::from_rgb(17, 139, 98)
                } else {
                    INK
                },
            );
        }
        p.text(
            pos2(x + 33., y - 10.),
            Align2::LEFT_CENTER,
            cut(&label, 18),
            FontId::proportional(if compact { 16. } else { 19. }),
            INK,
        );
        let subtitle = if self.speaking {
            "F10 to stop"
        } else if self.page == Page::Review {
            "F9 approve    F10 cancel"
        } else if active && !self.preview.is_empty() {
            &self.preview
        } else if !self.notice.is_empty() && compact && !active {
            &self.notice
        } else if active {
            if self.hold {
                "Release to run"
            } else {
                "Click to stop"
            }
        } else if compact {
            "Click to listen"
        } else {
            "Voice and text commands"
        };
        p.text(
            pos2(x + 33., y + 11.),
            Align2::LEFT_CENTER,
            cut(subtitle, if compact { 19 } else { 31 }),
            FontId::proportional(12.5),
            DIM,
        );
        let expand = Rect::from_center_size(face.left_center() - vec2(21., 0.), Vec2::splat(34.));
        if compact {
            let center = expand.center() - vec2(40., 0.);
            let keyboard = ui
                .interact(
                    Rect::from_center_size(center, Vec2::splat(36.)),
                    ui.id().with("type"),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Type a command, question or screen task");
            p.circle_filled(center, 17., if keyboard.hovered() { MINT } else { FOAM });
            water(
                p,
                Rect::from_center_size(center, Vec2::splat(34.)),
                &keyboard,
            );
            p.rect_stroke(
                Rect::from_center_size(center, vec2(21., 15.)),
                4,
                (1.5, INK),
                egui::StrokeKind::Inside,
            );
            for row in [-3., 0.] {
                for col in -2..=2 {
                    p.circle_filled(center + vec2(col as f32 * 3.3, row), 0.9, INK);
                }
            }
            p.line_segment(
                [center + vec2(-4., 3.5), center + vec2(4., 3.5)],
                (1.5, INK),
            );
            if keyboard.clicked() {
                if self.correction.is_some() && self.entry.is_empty() && !self.busy {
                    self.edit_request();
                }
                self.end_voice();
                self.page = Page::Desk;
                self.focus_entry = true;
            }
        }
        let arrow = ui.interact(expand, ui.id().with("open"), Sense::click());
        p.circle_filled(
            expand.center(),
            16.,
            if arrow.hovered() { MINT } else { FOAM },
        );
        water(p, expand.shrink(1.), &arrow);
        let mid = expand.center();
        if compact {
            for i in -1..=1 {
                p.circle_filled(mid + vec2(5. * i as f32, 0.), 1.6, INK);
            }
        } else {
            for d in [-1., 1.] {
                p.line_segment(
                    [mid + vec2(-5., 5. * d), mid + vec2(5., -5. * d)],
                    (1.8, INK),
                );
            }
        }
        if arrow
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(if compact {
                "Open Canopy"
            } else {
                "Return to floating mode"
            })
            .clicked()
        {
            if self.page == Page::Review {
                self.dismiss();
            } else {
                self.page = if compact { Page::Desk } else { Page::Bubble };
                self.prefs["floating"] = json!(!compact);
                self.persist();
            }
        }
        if self.glide.as_ref().is_some_and(|g| g.animate) {
            p.circle_filled(face.center(), 28., INK);
            p.circle_stroke(face.center(), 15., (2., MINT));
        } else if pointer_friend(ui, face, active, self.speaking, level, self.motion()) {
            if self.pending.is_some() {
                self.stop();
            } else {
                self.toggle();
            }
        }
    }
    fn desk_ui(&mut self, ui: &mut Ui) {
        let short = self.layout.actual.y < 390.;
        if short {
            ui.spacing_mut().item_spacing.y = 5.;
        } else {
            ui.add_space(6.);
        }
        ui.horizontal(|ui| {
            for (mode, label) in [
                (EntryMode::Command, "Command"),
                (EntryMode::Ask, "Ask"),
                (EntryMode::Screen, "Screen task"),
            ] {
                if ui
                    .selectable_value(&mut self.entry_mode, mode, RichText::new(label).size(14.))
                    .clicked()
                {
                    self.focus_entry = true;
                }
            }
        });
        let (hint, help) = match self.entry_mode {
            EntryMode::Command => (
                "Open LibreOffice",
                "Press Enter to send. Switch apps for typing or shortcuts.",
            ),
            EntryMode::Ask => (
                "Why does rain smell good?",
                if self.mode == 0 {
                    "Ask Qwen on this device."
                } else {
                    "F9 sends your question to the selected model."
                },
            ),
            EntryMode::Screen => (
                "Find the search box",
                "Review screen sharing and proposed clicks or typing.",
            ),
        };
        ui.horizontal(|ui| {
            let field = ui.add_sized(
                [ui.available_width() - 78., 42.],
                egui::TextEdit::singleline(&mut self.entry)
                    .margin(vec2(12., 11.))
                    .font(egui::FontId::proportional(15.))
                    .hint_text(hint),
            );
            if std::mem::take(&mut self.focus_entry) {
                ui.ctx().send_viewport_cmd(View::Focus);
                field.request_focus();
            }
            if field.clicked() || field.changed() {
                self.end_voice();
            }
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let send = ui
                .add_enabled_ui(!self.busy && !self.entry.trim().is_empty(), |ui| {
                    pill(ui, "Send", true)
                })
                .inner;
            if enter || send.clicked() {
                self.send_entry();
                if self.page == Page::Desk {
                    field.request_focus();
                }
            }
        });
        if !short {
            ui.label(RichText::new(help).size(12.).color(DIM));
            ui.add_space(6.);
        }
        let message = if !self.preview.is_empty() {
            self.preview.clone()
        } else if !self.response.is_empty() {
            let count = (self.reply_at.elapsed().as_secs_f32() * 120.) as usize + 1;
            if self.motion() && count < self.response.chars().count() {
                ui.ctx().request_repaint();
                self.response.chars().take(count).collect()
            } else {
                self.response.clone()
            }
        } else if !self.notice.is_empty() {
            self.notice.clone()
        } else {
            "Type “open” followed by an app name, or try “show grid” to point at a spot.".into()
        };
        egui::Frame::new()
            .corner_radius(18)
            .fill(FOAM)
            .inner_margin(if short { 8 } else { 14 })
            .show(ui, |ui| {
                ui.set_min_size(vec2(ui.available_width(), if short { 35. } else { 71. }));
                let editable = self.correction.is_some() && self.entry.is_empty() && !self.busy;
                ui.horizontal_top(|ui| {
                    if editable && pill(ui, "Edit", false).clicked() {
                        self.edit_request();
                    }
                    egui::ScrollArea::vertical()
                        .max_height(if short { 40. } else { 82. })
                        .stick_to_bottom(!self.preview.is_empty())
                        .show(ui, |ui| {
                            ui.label(RichText::new(message).size(15.).color(INK));
                        });
                });
            });
        ui.add_space(if short { 3. } else { 10. });
        ui.horizontal_wrapped(|ui| {
            if pill(ui, "Settings", true).clicked() {
                self.end_voice();
                self.page = Page::Settings;
            }
            if pill(
                ui,
                if self.grid.is_some() {
                    "Hide grid"
                } else {
                    "Grid"
                },
                false,
            )
            .clicked()
            {
                self.grid = if self.grid.is_some() {
                    None
                } else {
                    Some(self.screen)
                };
            }
            if pill(ui, "Stop", false).clicked() {
                self.stop();
            }
            if pill(ui, "Quit", false).clicked() {
                ui.ctx().send_viewport_cmd(View::Close);
            }
        });
    }
    fn settings_ui(&mut self, ui: &mut Ui) {
        let mut change = false;
        ui.add_space(8.);
        ui.horizontal(|ui| {
            ui.heading("Settings");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill(ui, "Done", true).clicked() {
                    self.page = Page::Desk;
                }
            });
        });
        ui.add_space(12.);
        egui::ScrollArea::vertical().max_height(ui.available_height()-8.).show(ui,|ui|{
            ui.horizontal(|ui|{
                ui.label("Talk button");
                egui::ComboBox::from_id_salt("binding").width(150.).selected_text(self.button()).show_ui(ui,|ui|{
                    for name in input::BUTTONS{
                        if ui.selectable_label(self.button()==*name,*name).clicked(){
                            self.stop();self.prefs["talk_key"]=json!(name);*self.binding.lock().unwrap()=name.to_string();change=true;
                        }
                    }
                });
            });
            ui.horizontal(|ui|{
                for (value,name) in [("hold","Hold"),("tap","Tap once"),("continuous","Continuous")]{
                    let selected=self.prefs["activation"]==value || (self.prefs["activation"].is_null()&&value=="hold");
                    if ui.selectable_label(selected,name).clicked(){self.stop();self.prefs["activation"]=json!(value);change=true;}
                }
            });
            ui.label(RichText::new("F10 stops listening. Nearby speech can trigger actions. Changes to launch listening apply the next time you open Canopy.").small().color(DIM));
            for (key,name,default) in [("listen_on_start","Listen when Canopy opens",true),("pointer","Pointer commands only",false),("review_voice","Review spoken actions and every screen step",false),("motion","Smooth pointer and animations",true),("read_aloud","Read replies aloud",true)]{
                let mut flag=self.prefs[key].as_bool().unwrap_or(default);
                if ui.checkbox(&mut flag,name).changed(){
                    if key=="pointer" || (key=="read_aloud" && self.speaking){self.stop();}
                    self.prefs[key]=json!(flag);change=true;
                }
            }
            ui.add_space(8.);
            ui.label(RichText::new("Questions and vision").strong());
            let modes=["On this device","Local server","Hosted API"];
            let old=self.mode;
            egui::ComboBox::from_id_salt("api").selected_text(modes[self.mode]).show_ui(ui,|ui|{
                for (i,name) in modes.iter().enumerate(){ui.selectable_value(&mut self.mode,i,*name);}
            });
            if old!=self.mode{
                self.stop();
                self.custom=model::Api{url:if self.mode==1{"http://127.0.0.1:11434/v1"}else{"https://api.openai.com/v1"}.into(),
                    name:if self.mode==1{"gemma3:4b"}else{"gpt-4.1-mini"}.into(),token:String::new()};
            }
            if self.mode==0{
                let title=if self.busy{"Cancel"}else if self.warm{"Unload model"}else if self.ready{"Warm up Qwen"}else{"Download Qwen · 2.3 GB"};
                if pill(ui,title,true).clicked(){
                    if self.busy{self.stop();}
                    else{
                        self.stop();
                        let engine=self.engine.clone();let stop=self.stop.clone();
                        if self.warm{engine.lock().unwrap().close();self.warm=false;self.notice="Unloaded".into();}
                        else if self.ready{self.notice="Starting Qwen…".into();self.job(move||{engine.lock().unwrap().start(&stop)?;Ok(Update::Warmed)});}
                        else{
                            self.notice="Preparing download…".into();
                            let tx=self.tx.clone();let id=self.serial;
                            self.job(move||{model::install(stop,|s|{let _=tx.send(JobResult(id,Update::Progress(s)));})?;Ok(Update::Installed)});
                        }
                    }
                }
            }else{
                ui.label("API base URL");
                if ui.text_edit_singleline(&mut self.custom.url).changed(){self.custom.token.clear();}
                ui.label("Model");ui.text_edit_singleline(&mut self.custom.name);
                if self.mode==2{ui.add(egui::TextEdit::singleline(&mut self.custom.token).password(true).hint_text("API key · this session only"));}
            }
            ui.label(&self.notice);
            if ui.add_enabled_ui(!self.busy, |ui| pill(ui,&format!("Refresh {} installed apps",self.catalog.len()),false)).inner.clicked(){
                self.end_voice();
                self.refresh_apps(None);
            }
        });
        if change {
            self.persist();
        }
    }
    fn review_ui(&mut self, ui: &mut Ui) {
        let buttons = if ui.available_width() < 352. {
            110.
        } else {
            62.
        };
        egui::ScrollArea::vertical()
            .id_salt("review details")
            .auto_shrink([false, true])
            .max_height((ui.available_height() - buttons).max(40.))
            .show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(&self.review).size(16.)).wrap());
                if let Some(Approval::Launch(choices)) = &self.pending {
                    for (i, a) in choices.iter().enumerate() {
                        ui.selectable_value(&mut self.selected, i, &a.name);
                        ui.label(RichText::new(a.path.to_string_lossy()).size(11.).color(DIM));
                    }
                }
            });
        ui.add_space(12.);
        ui.horizontal_wrapped(|ui| {
            if pill(ui, "F9 Approve", true).clicked() {
                if let Err(e) = self.approve() {
                    self.notice = e.to_string();
                }
            }
            if self.correction.is_some()
                && self.entry.is_empty()
                && pill(ui, "Edit", false).clicked()
            {
                self.edit_request();
            }
            if pill(ui, "Skip", false).clicked() {
                self.dismiss();
            }
            if pill(ui, "F10 Stop", false).clicked() {
                self.stop();
            }
        });
    }
}
impl eframe::App for Desk {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.previous.is_none() {
            let mut visuals = egui::Visuals::light();
            visuals.override_text_color = Some(INK);
            visuals.selection.bg_fill = MINT;
            visuals.extreme_bg_color = FOAM;
            visuals.widgets.inactive.bg_fill = FOAM;
            visuals.widgets.inactive.weak_bg_fill = FOAM;
            visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(12);
            visuals.widgets.active.corner_radius = egui::CornerRadius::same(12);
            visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(12);
            visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;
            ctx.set_visuals(visuals);
            ctx.style_mut(|s| {
                s.spacing.button_padding = vec2(12., 7.);
                s.spacing.item_spacing = vec2(8., 8.);
                s.spacing.interact_size.y = 26.;
            });
        }
        if let Err(e) = self.tick(ctx) {
            self.queue.clear();
            self.approved_pointer = None;
            self.after_visual = false;
            self.visual = false;
            self.glide = None;
            self.capturing = false;
            self.overlay.restore_cursor();
            self.busy = false;
            self.notice = e.to_string();
        }
        if self.smoke {
            self.smoke_test(ctx);
        }
        self.layout_window(ctx, frame);
        let compact = self.page == Page::Bubble;
        if !compact && self.layout.actual.y < 120. && self.layout.requested.y > 120. {
            ctx.request_repaint_after(Duration::from_millis(16));
            return;
        }
        if self.transparent {
            ctx.request_repaint_after(Duration::from_millis(if self.busy { 40 } else { 10 }));
            return;
        }
        let corner = if compact { 40 } else { 28 };
        let panel = egui::Frame::new()
            .fill(Color::from_rgba_unmultiplied(247, 253, 248, 247))
            .stroke((1., Color::from_rgb(196, 224, 211)))
            .corner_radius(corner)
            .inner_margin(if compact { 7 } else { 17 });
        egui::CentralPanel::default().frame(panel).show(ctx, |ui| {
            self.header(ui, compact);
            if !compact {
                match self.page {
                    Page::Desk => {
                        egui::ScrollArea::vertical()
                            .id_salt("desk body")
                            .auto_shrink([false, true])
                            .show(ui, |ui| self.desk_ui(ui));
                    }
                    Page::Review => self.review_ui(ui),
                    Page::Settings => self.settings_ui(ui),
                    _ => (),
                }
            }
        });
        let ms = if self.glide.is_some() || !self.queue.is_empty() {
            10
        } else if self.busy
            || self.after_visual
            || self.mic != Mic::Off
            || self.continuous
            || self.speaking
            || self.smoke
            || self.ring.is_some()
        {
            35
        } else {
            350
        };
        ctx.request_repaint_after(Duration::from_millis(ms));
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_leaves_room_for_target() {
        let point = pos2(224., 162.);
        let rect = Rect::from_min_size(pos2(168., 20.), vec2(448., 328.));
        let placed = avoid_target(rect, vec2(640., 360.), point);
        assert!(!placed.expand(24.).contains(point));
        assert!(placed.right() <= 640. && placed.width() >= 355.);
    }
    #[test]
    fn panels_fit_at_screen_edges() {
        for screen in [vec2(1280., 720.), vec2(640., 360.), vec2(360., 480.)] {
            for page in [Page::Bubble, Page::Desk, Page::Review, Page::Settings] {
                let size = panel_size(page, screen);
                for anchor in [pos2(0., -45.), pos2(1896., 1024.)] {
                    let origin = panel_origin(anchor, size, screen);
                    assert!(origin.x >= 0. && origin.y >= 0.);
                    assert!(origin.x + size.x <= screen.x && origin.y + size.y <= screen.y);
                }
            }
        }
    }
}
