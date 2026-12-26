//! The grid has no fill and no input region. X11 uses shaped windows, so the
//! screen is visible even with a non-compositing window manager.
use anyhow::Result;
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area(pub i32, pub i32, pub i32, pub i32);
impl Area {
    pub fn cell(self, n: u64) -> Self {
        let Self(x, y, w, h) = self;
        let i = n as i32 - 1;
        let (col, row) = (i % 3, i / 3);
        Self(
            x + w * col / 3,
            y + h * row / 3,
            w * (col + 1) / 3 - w * col / 3,
            h * (row + 1) / 3 - h * row / 3,
        )
    }
    pub fn center(self) -> (i32, i32) {
        (self.0 + self.2 / 2, self.1 + self.3 / 2)
    }
}

#[cfg(target_os = "linux")]
mod native {
    use super::*;
    use x11rb::{
        connection::Connection,
        protocol::{
            shape::{self, SK, SO},
            xproto::*,
        },
        rust_connection::RustConnection,
        COPY_DEPTH_FROM_PARENT,
    };
    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle {
        Rectangle {
            x: x as i16,
            y: y as i16,
            width: w as u16,
            height: h as u16,
        }
    }
    pub fn rounded(w: i32, h: i32, r: i32) -> Vec<Rectangle> {
        if w == 0 {
            return vec![];
        }
        let mut v = vec![rect(0, r, w, h - 2 * r)];
        for i in 0..r {
            let inset = r - ((r * r - (i - r) * (i - r)) as f32).sqrt().round() as i32;
            v.push(rect(inset, i, w - 2 * inset, 1));
            v.push(rect(inset, h - 1 - i, w - 2 * inset, 1));
        }
        v
    }
    pub fn clip(
        id: u32,
        w: i32,
        h: i32,
        r: i32,
        focusable: bool,
        request_focus: bool,
    ) -> Result<()> {
        let (c, _) = x11rb::connect(None)?;
        shape::rectangles(
            &c,
            SO::SET,
            SK::BOUNDING,
            ClipOrdering::UNSORTED,
            id,
            0,
            0,
            &rounded(w, h, r),
        )?
        .check()?;
        use x11rb::properties::WmHints;
        WmHints {
            input: Some(focusable),
            ..Default::default()
        }
        .set(&c, id)?
        .check()?;
        // The floating panel is deliberately non-activating. The user
        // explicitly pressed its keyboard button, so focus the text panel
        // even on X11 desktops without a window manager.
        if focusable && request_focus {
            c.set_input_focus(InputFocus::PARENT, id, x11rb::CURRENT_TIME)?
                .check()?;
        }
        Ok(())
    }
    pub struct Overlay {
        c: RustConnection,
        root: u32,
        grid: Option<(Area, u32, u32)>,
        bubble: Option<(u32, u32)>,
    }
    impl Overlay {
        pub fn new() -> Result<Self> {
            let (c, n) = x11rb::connect(None)?;
            let root = c.setup().roots[n].root;
            Ok(Self {
                c,
                root,
                grid: None,
                bubble: None,
            })
        }
        fn window(
            &self,
            area: Area,
            mask: &[Rectangle],
            light: &[Rectangle],
        ) -> Result<(u32, u32)> {
            let c = &self.c;
            let id = c.generate_id()?;
            let Area(x, y, w, h) = area;
            let (w, h) = (w as u16, h as u16);
            let pix = c.generate_id()?;
            c.create_pixmap(
                c.get_geometry(self.root)?.reply()?.depth,
                pix,
                self.root,
                w,
                h,
            )?;
            let gc = c.generate_id()?;
            c.create_gc(gc, pix, &CreateGCAux::new().foreground(0x103c35))?;
            c.poly_fill_rectangle(pix, gc, &[rect(0, 0, w as _, h as _)])?;
            c.change_gc(gc, &ChangeGCAux::new().foreground(0xbfffc8))?;
            c.poly_fill_rectangle(pix, gc, light)?;
            c.free_gc(gc)?;
            c.create_window(
                COPY_DEPTH_FROM_PARENT,
                id,
                self.root,
                x as i16,
                y as i16,
                w,
                h,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &CreateWindowAux::new()
                    .override_redirect(1)
                    .background_pixmap(pix),
            )?
            .check()?;
            shape::rectangles(
                c,
                SO::SET,
                SK::BOUNDING,
                ClipOrdering::UNSORTED,
                id,
                0,
                0,
                mask,
            )?
            .check()?;
            shape::rectangles(c, SO::SET, SK::INPUT, ClipOrdering::UNSORTED, id, 0, 0, &[])?
                .check()?;
            c.map_window(id)?;
            Ok((id, pix))
        }
        fn remove(&self, id: u32, pix: u32) -> Result<()> {
            self.c.destroy_window(id)?;
            self.c.free_pixmap(pix)?;
            Ok(())
        }
        pub fn show(
            &mut self,
            _: &egui::Context,
            grid: Option<Area>,
            pointer: Option<(i32, i32)>,
        ) -> Result<()> {
            if self.grid.map(|g| g.0) != grid {
                if let Some((_, id, pix)) = self.grid.take() {
                    self.remove(id, pix)?;
                }
                if let Some(area @ Area(_, _, w, h)) = grid {
                    let mut mask = vec![];
                    let mut light = vec![];
                    for i in 1..=2 {
                        mask.extend([rect(i * w / 3 - 1, 0, 3, h), rect(0, i * h / 3 - 1, w, 3)]);
                        light.extend([rect(i * w / 3, 0, 1, h), rect(0, i * h / 3, w, 1)]);
                    }
                    // Bitmap labels need no desktop font service. One corner per cell.
                    let digits = [
                        [2, 6, 2, 2, 7],
                        [7, 1, 7, 4, 7],
                        [7, 1, 7, 1, 7],
                        [5, 5, 7, 1, 1],
                        [7, 4, 7, 1, 7],
                        [7, 4, 7, 5, 7],
                        [7, 1, 2, 2, 2],
                        [7, 5, 7, 5, 7],
                        [7, 5, 7, 1, 7],
                    ];
                    let s = (w.min(h) / 75).clamp(1, 4);
                    let side = 9 * s;
                    for (index, rows) in digits.iter().enumerate() {
                        let Area(x, y, _, _) = Area(0, 0, w, h).cell(index as u64 + 1);
                        let (x, y) = (x + 2 * s, y + 2 * s);
                        for mut piece in rounded(side, side, side / 2 - 1) {
                            piece.x += x as i16;
                            piece.y += y as i16;
                            mask.push(piece);
                        }
                        for (row, bits) in rows.iter().enumerate() {
                            for col in 0..3 {
                                if bits & (4 >> col) != 0 {
                                    light.push(rect(
                                        x + (3 + col) * s,
                                        y + (row as i32 + 2) * s,
                                        s,
                                        s,
                                    ));
                                }
                            }
                        }
                    }
                    let (id, pix) = self.window(area, &mask, &light)?;
                    self.grid = Some((area, id, pix));
                }
            }
            if let Some((x, y)) = pointer {
                if self.bubble.is_none() {
                    let mut mask = vec![];
                    let mut light = vec![];
                    for dy in -21..=21 {
                        for dx in -21..=21 {
                            let d = dx * dx + dy * dy;
                            let dot = rect(dx + 22, dy + 22, 1, 1);
                            if (144..=441).contains(&d) {
                                mask.push(dot);
                            }
                            if (196..=361).contains(&d) {
                                light.push(dot);
                            }
                        }
                    }
                    self.bubble = Some(self.window(Area(x - 22, y - 22, 44, 44), &mask, &light)?);
                }
                self.c.configure_window(
                    self.bubble.unwrap().0,
                    &ConfigureWindowAux::new().x(x - 22).y(y - 22),
                )?;
            } else if let Some((id, pix)) = self.bubble.take() {
                self.remove(id, pix)?;
            }
            self.c.flush()?;
            Ok(())
        }
    }
}
#[cfg(target_os = "linux")]
pub use native::{clip, Overlay};

#[cfg(not(target_os = "linux"))]
pub struct Overlay;
#[cfg(not(target_os = "linux"))]
impl Overlay {
    pub fn new() -> Result<Self> {
        Ok(Self)
    }
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        grid: Option<Area>,
        pointer: Option<(i32, i32)>,
    ) -> Result<()> {
        use egui::*;
        if grid.is_none() && pointer.is_none() {
            return Ok(());
        }
        let scale = if cfg!(target_os = "macos") {
            1.0
        } else {
            ctx.pixels_per_point()
        };
        let size = ctx.input(|i| i.viewport().monitor_size.unwrap_or(vec2(1920., 1080.)));
        let view = ViewportBuilder::default()
            .with_decorations(false)
            .with_transparent(true)
            .with_active(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_mouse_passthrough(true)
            .with_position(Pos2::ZERO)
            .with_inner_size(size);
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("Canopy overlay"),
            view,
            move |ctx, _| {
                let p = ctx.layer_painter(LayerId::new(Order::Background, Id::new("linework")));
                let ink = Color32::from_rgb(16, 60, 53);
                let mint = Color32::from_rgb(191, 255, 200);
                let pos = |x: i32, y: i32| pos2(x as f32 / scale, y as f32 / scale);
                if let Some(area @ Area(x, y, w, h)) = grid {
                    for n in 1..=2 {
                        for (width, c) in [(3., ink), (1., mint)] {
                            p.line_segment(
                                [pos(x + n * w / 3, y), pos(x + n * w / 3, y + h)],
                                (width, c),
                            );
                            p.line_segment(
                                [pos(x, y + n * h / 3), pos(x + w, y + n * h / 3)],
                                (width, c),
                            );
                        }
                    }
                    let r = (w.min(h) as f32 / scale / 24.).clamp(5., 16.);
                    for n in 1..=9 {
                        let Area(x, y, _, _) = area.cell(n);
                        let center = pos(x, y) + Vec2::splat(r + 3.);
                        p.circle(center, r, ink, (1., mint));
                        p.text(
                            center,
                            Align2::CENTER_CENTER,
                            n,
                            FontId::proportional(r * 1.25),
                            mint,
                        );
                    }
                }
                if let Some((x, y)) = pointer {
                    for (width, c) in [(8., ink), (5., mint)] {
                        p.circle_stroke(pos(x, y), 16., (width, c));
                    }
                }
            },
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn precise_grid() {
        let a = Area(0, 0, 1366, 768);
        assert_eq!(a.cell(9).0 + a.cell(9).2, 1366);
        assert_eq!(a.cell(5).cell(2).center(), (682, 298));
    }
}
