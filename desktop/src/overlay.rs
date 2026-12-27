//! The grid has no fill and no input region. X11 uses shaped windows, so the
//! screen is visible even with a non-compositing window manager.
use crate::ripple::{Ripple, Wave, TILE};
use anyhow::Result;
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area(pub i32, pub i32, pub i32, pub i32);
impl Area {
    pub fn contains(self, (x, y): (i32, i32)) -> bool {
        (self.0..self.0 + self.2).contains(&x) && (self.1..self.1 + self.3).contains(&y)
    }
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

pub const ACTIVE_POINTER: [u8; 3] = [255, 214, 135];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorStyle {
    height: i32,
    happy: bool,
}
impl CursorStyle {
    pub fn new(phase: Option<f32>) -> Self {
        Self {
            height: 38,
            happy: phase.is_some_and(|t| (0.06..0.84).contains(&t)),
        }
    }
}
type Traveling = ((i32, i32), CursorStyle);

// Pixel runs of the panel character, relative to its hot spot. The X11
// window shape and the other platforms' transparent viewport share this art.
fn cursor_runs(height: i32, happy: bool, mut run: impl FnMut(i32, i32, i32, bool)) {
    let outline = [
        (0, 0),
        (34, 15),
        (19, 20),
        (27, 33),
        (19, 38),
        (11, 24),
        (3, 34),
    ];
    let inside = |x: i32, y: i32| {
        let mut hit = false;
        let mut a = outline[outline.len() - 1];
        for b in outline {
            // Test pixel centers without dividing and rounding away the tip.
            let (lo, hi) = if a.1 <= b.1 { (a, b) } else { (b, a) };
            if (lo.1..hi.1).contains(&y)
                && (2 * (x - lo.0) + 1) * (hi.1 - lo.1) < (2 * (y - lo.1) + 1) * (hi.0 - lo.0)
            {
                hit = !hit;
            }
            a = b;
        }
        hit
    };
    let width = (height * 35 + 19) / 38;
    for row in 0..height {
        let y = row * 38 / height;
        let mut start = 0;
        let mut previous = None;
        for col in 0..=width {
            let x = col * 35 / width;
            let eye = if happy {
                // Two small upward arcs, following the tilt of the face.
                let arc = |cx: i32, cy: i32| {
                    let d = (x - cx).abs();
                    d <= 2 && (0..=1).contains(&(y - cy - d))
                };
                arc(7, 12) || arc(14, 14)
            } else {
                ((6..9).contains(&x) && (11..16).contains(&y))
                    || ((12..15).contains(&x) && (13..18).contains(&y))
            };
            let pixel = if inside(x, y) {
                Some(
                    !eye && [(2, 0), (-2, 0), (0, 2), (0, -2)]
                        .iter()
                        .all(|(dx, dy)| inside(x + dx, y + dy)),
                )
            } else {
                None
            };
            if pixel != previous {
                if let Some(light) = previous {
                    run(start, row, col - start, light);
                }
                start = col;
                previous = pixel;
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod native {
    use super::*;
    use x11rb::{
        connection::Connection,
        protocol::{
            shape::{self, SK, SO},
            xfixes::ConnectionExt as _,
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
        passthrough: bool,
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
        // A visible panel can pass input through while Canopy acts underneath.
        if passthrough {
            shape::rectangles(
                &c,
                SO::SET,
                SK::INPUT,
                ClipOrdering::UNSORTED,
                id,
                0,
                0,
                &[],
            )?
            .check()?;
        } else {
            shape::mask(&c, SO::SET, SK::INPUT, id, 0, 0, x11rb::NONE)?.check()?;
        }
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
        cursor: Option<(u32, u32)>,
        style: Option<CursorStyle>,
        landing: Option<(u32, u32)>,
        crest: Option<(u32, u32)>,
        rgba_visual: Option<u32>,
        approval: Option<(u8, ModMask)>,
        wait_release: bool,
        rgb24: bool,
        can_hide: bool,
        hidden: bool,
    }
    impl Overlay {
        pub fn new() -> Result<Self> {
            let (c, n) = x11rb::connect(None)?;
            let root = c.setup().roots[n].root;
            let can_hide = c
                .xfixes_query_version(5, 0)
                .ok()
                .and_then(|v| v.reply().ok())
                .is_some_and(|v| v.major_version >= 4);
            Ok(Self {
                root,
                rgb24: c.setup().roots[n].root_depth == 24,
                grid: None,
                bubble: None,
                cursor: None,
                style: None,
                rgba_visual: {
                    let selection = c
                        .intern_atom(false, format!("_NET_WM_CM_S{n}").as_bytes())?
                        .reply()?
                        .atom;
                    if c.get_selection_owner(selection)?.reply()?.owner == 0 {
                        None
                    } else {
                        c.setup().roots[n]
                            .allowed_depths
                            .iter()
                            .filter(|d| d.depth == 32)
                            .flat_map(|d| &d.visuals)
                            .find(|v| {
                                v.class == VisualClass::TRUE_COLOR
                                    && v.red_mask == 0xff0000
                                    && v.green_mask == 0xff00
                                    && v.blue_mask == 0xff
                            })
                            .map(|v| v.visual_id)
                    }
                },
                c,
                landing: None,
                crest: None,
                approval: None,
                wait_release: false,
                can_hide,
                hidden: false,
            })
        }
        // A passive grab consumes only the approval shortcut, only during a
        // review. Polling alone would also trigger the focused program's action.
        pub fn approval_key(&mut self, pending: bool, functions: bool) -> Result<bool> {
            let c = &self.c;
            let locks = [
                ModMask::default(),
                ModMask::LOCK,
                ModMask::M2,
                ModMask::LOCK | ModMask::M2,
            ];
            if !pending {
                if let Some((code, modifier)) = self.approval.take() {
                    for lock in locks {
                        c.ungrab_key(code, self.root, modifier | lock)?;
                    }
                    c.flush()?;
                }
            }
            let down = |code: u8| -> Result<bool> {
                let bits = c.query_keymap()?.reply()?.keys;
                Ok(bits[code as usize / 8] & (1 << (code % 8)) != 0)
            };
            let mut pressed = false;
            while let Some(event) = c.poll_for_event()? {
                if let x11rb::protocol::Event::KeyPress(key) = event {
                    pressed |= !self.wait_release
                        && self.approval.is_some_and(|(code, _)| key.detail == code)
                        && key.response_type & 0x80 == 0;
                }
            }
            if pending && self.approval.is_none() {
                let first = c.setup().min_keycode;
                let map = c
                    .get_keyboard_mapping(first, c.setup().max_keycode - first + 1)?
                    .reply()?;
                let symbol = if functions { 0xffc6 } else { 0x20 }; // F9 or space
                if let Some(index) = map
                    .keysyms
                    .chunks(map.keysyms_per_keycode as usize)
                    .position(|row| row.first() == Some(&symbol))
                {
                    let code = first + index as u8;
                    let modifier = if functions {
                        ModMask::default()
                    } else {
                        ModMask::CONTROL
                    };
                    for lock in locks {
                        // In case of a conflict, leave that shortcut to its owner.
                        let _ = c
                            .grab_key(
                                false,
                                self.root,
                                modifier | lock,
                                code,
                                GrabMode::ASYNC,
                                GrabMode::ASYNC,
                            )?
                            .check();
                    }
                    self.wait_release = down(code)?;
                    self.approval = Some((code, modifier));
                }
            }
            if let Some((code, _)) = self.approval {
                if self.wait_release {
                    self.wait_release = down(code)?;
                }
            }
            Ok(pressed)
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
        pub fn restore_cursor(&mut self) {
            if self.hidden {
                if let Ok(cookie) = self.c.xfixes_show_cursor(self.root) {
                    if cookie.check().is_ok() {
                        self.hidden = false;
                    }
                }
            }
            if let Some((id, pix)) = self.cursor.take() {
                let _ = self.remove(id, pix);
                let _ = self.c.flush();
            }
        }

        // Only redraw when the expression or display scale changes. The same pixmap
        // and click-through window follow the sprite throughout both legs.
        fn sprite(&mut self, x: i32, y: i32, style: CursorStyle) -> Result<()> {
            if self.cursor.is_none() {
                self.cursor = Some(self.window(Area(x, y, 128, 128), &[], &[])?);
                self.style = None;
                if self.can_hide && !self.hidden {
                    self.hidden = self.c.xfixes_hide_cursor(self.root)?.check().is_ok();
                }
            }
            let (id, pix) = self.cursor.unwrap();
            let c = &self.c;
            if self.style != Some(style) {
                let (mut mask, mut light) = (vec![], vec![]);
                cursor_runs(style.height, style.happy, |x, y, w, bright| {
                    let row = rect(x, y, w, 1);
                    mask.push(row);
                    if bright {
                        light.push(row);
                    }
                });
                let [r, g, b] = ACTIVE_POINTER;
                self.paint(
                    id,
                    pix,
                    &mask,
                    &light,
                    0x103c35,
                    u32::from_be_bytes([0, r, g, b]),
                )?;
                self.style = Some(style);
            }
            c.configure_window(
                id,
                &ConfigureWindowAux::new()
                    .x(x)
                    .y(y)
                    .stack_mode(StackMode::ABOVE),
            )?;
            Ok(())
        }
        fn paint(
            &self,
            id: u32,
            pix: u32,
            mask: &[Rectangle],
            light: &[Rectangle],
            ink: u32,
            fill: u32,
        ) -> Result<()> {
            let c = &self.c;
            let gc = c.generate_id()?;
            c.create_gc(gc, pix, &CreateGCAux::new().foreground(ink))?;
            c.poly_fill_rectangle(pix, gc, mask)?;
            c.change_gc(gc, &ChangeGCAux::new().foreground(fill))?;
            c.poly_fill_rectangle(pix, gc, light)?;
            c.free_gc(gc)?;
            shape::rectangles(
                c,
                SO::SET,
                SK::BOUNDING,
                ClipOrdering::UNSORTED,
                id,
                0,
                0,
                mask,
            )?;
            c.clear_area(false, id, 0, 0, 0, 0)?;
            Ok(())
        }
        pub fn sample(&self, point: (i32, i32), screen: Area) -> Ripple {
            let area @ Area(x, y, w, h) = Ripple::bounds(point, screen);
            if !self.rgb24 {
                return Ripple::new(point, area, vec![]);
            }
            let mut pixels = self
                .c
                .get_image(
                    ImageFormat::Z_PIXMAP,
                    self.root,
                    x as _,
                    y as _,
                    w as _,
                    h as _,
                    u32::MAX,
                )
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .filter(|image| image.depth == 24 && image.data.len() == (w * h * 4) as usize)
                .map(|image| image.data)
                .unwrap_or_default();
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            Ripple::new(point, area, pixels)
        }

        // Per-pixel alpha keeps the sheen translucent even above live video.
        // An empty input shape lets all input reach the underlying window.
        fn glass_window(&self, area: Area, visual: u32) -> Result<(u32, u32)> {
            let Area(x, y, w, h) = area;
            let c = &self.c;
            let (id, pix, map) = (c.generate_id()?, c.generate_id()?, c.generate_id()?);
            c.create_colormap(ColormapAlloc::NONE, map, self.root, visual)?;
            c.create_pixmap(32, pix, self.root, w as u16, h as u16)?;
            c.create_window(
                32,
                id,
                self.root,
                x as i16,
                y as i16,
                w as u16,
                h as u16,
                0,
                WindowClass::INPUT_OUTPUT,
                visual,
                &CreateWindowAux::new()
                    .override_redirect(1)
                    .colormap(map)
                    .border_pixel(0)
                    .background_pixmap(pix),
            )?
            .check()?;
            c.free_colormap(map)?;
            shape::rectangles(c, SO::SET, SK::INPUT, ClipOrdering::UNSORTED, id, 0, 0, &[])?;
            Ok((id, pix))
        }
        fn crest(&mut self, outer: Option<&Wave>, impact: Option<&Ripple>) -> Result<()> {
            let Some(wave) = outer else {
                if let Some((id, pix)) = self.crest.take() {
                    self.remove(id, pix)?;
                }
                return Ok(());
            };
            let alpha = self.rgba_visual.is_some();
            let first = self.crest.is_none();
            if first {
                self.crest = Some(if let Some(visual) = self.rgba_visual {
                    self.glass_window(wave.area, visual)?
                } else if self.rgb24 {
                    self.window(wave.area, &[], &[])?
                } else {
                    return Ok(());
                });
            }
            let (id, pix) = self.crest.unwrap();
            let c = &self.c;
            let gc = c.generate_id()?;
            c.create_gc(gc, pix, &CreateGCAux::new().foreground(0))?;
            if alpha {
                c.poly_fill_rectangle(pix, gc, &[rect(0, 0, wave.area.2, wave.area.3)])?;
            }
            let mut mask = Vec::new();
            wave.tiles(impact, |x, y, tile| {
                for (row, line) in tile
                    .as_chunks_mut::<{ TILE * 4 }>()
                    .0
                    .iter_mut()
                    .enumerate()
                {
                    let mut start = None;
                    for (i, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        pixel.swap(0, 2);
                        if alpha {
                            continue;
                        }
                        // X11 without a compositor needs an opaque shaped rim.
                        if pixel[3] > 24 {
                            start.get_or_insert(i);
                            let base = (255 - pixel[3]) as u16;
                            for (component, tint) in pixel[..3].iter_mut().zip([211u16, 227, 180]) {
                                *component = component.saturating_add((tint * base / 255) as u8);
                            }
                        } else if let Some(a) = start.take() {
                            mask.push(rect(x + a as i32, y + row as i32, (i - a) as i32, 1));
                        }
                    }
                    if let Some(a) = start {
                        mask.push(rect(x + a as i32, y + row as i32, (TILE - a) as i32, 1));
                    }
                }
                c.put_image(
                    ImageFormat::Z_PIXMAP,
                    pix,
                    gc,
                    TILE as u16,
                    TILE as u16,
                    x as i16,
                    y as i16,
                    0,
                    if alpha { 32 } else { 24 },
                    tile,
                )?;
                Ok(())
            })?;
            c.free_gc(gc)?;
            if !alpha {
                shape::rectangles(
                    c,
                    SO::SET,
                    SK::BOUNDING,
                    ClipOrdering::UNSORTED,
                    id,
                    0,
                    0,
                    &mask,
                )?;
            } else if first {
                c.map_window(id)?;
            }
            c.clear_area(false, id, 0, 0, 0, 0)?;
            Ok(())
        }
        fn landing(&mut self, impact: Option<&Ripple>, traveling: Option<Traveling>) -> Result<()> {
            let Some(wave) = impact else {
                if let Some((id, pix)) = self.landing.take() {
                    self.remove(id, pix)?;
                }
                return Ok(());
            };
            let Area(left, top, w, h) = wave.area;
            let mut frame = wave.frame(wave.phase());
            // Composite the face last. Some X11 compositors keep a newly
            // mapped ripple above the sprite regardless of stacking requests.
            if let Some(((x, y), style)) = traveling {
                if let Some((id, pix)) = self.cursor.take() {
                    self.remove(id, pix)?;
                }
                let [r, g, b] = ACTIVE_POINTER;
                cursor_runs(style.height, style.happy, |dx, dy, width, bright| {
                    let row = y + dy - top;
                    if !(0..h).contains(&row) {
                        return;
                    }
                    let color = if bright {
                        [r, g, b, 255]
                    } else {
                        [16, 60, 53, 255]
                    };
                    let start = x + dx - left;
                    for col in start.max(0)..(start + width).min(w) {
                        let i = ((row * w + col) * 4) as usize;
                        frame[i..i + 4].copy_from_slice(&color);
                    }
                });
            }
            let mut mask = Vec::with_capacity(h as usize * 2);
            for (y, row) in frame.chunks_exact_mut(w as usize * 4).enumerate() {
                let mut start = None;
                for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    pixel.swap(0, 2);
                    if pixel[3] != 0 {
                        start.get_or_insert(x);
                    } else if let Some(left) = start.take() {
                        mask.push(rect(left as _, y as _, (x - left) as _, 1));
                    }
                }
                if let Some(left) = start {
                    mask.push(rect(left as _, y as _, w - left as i32, 1));
                }
            }
            if self.landing.is_none() {
                self.landing = Some(self.window(wave.area, &[], &[])?);
            }
            let (id, pix) = self.landing.unwrap();
            let c = &self.c;
            let gc = c.generate_id()?;
            c.create_gc(gc, pix, &CreateGCAux::new())?;
            c.put_image(
                ImageFormat::Z_PIXMAP,
                pix,
                gc,
                w as _,
                h as _,
                0,
                0,
                0,
                24,
                &frame,
            )?;
            c.free_gc(gc)?;
            shape::rectangles(
                c,
                SO::SET,
                SK::BOUNDING,
                ClipOrdering::UNSORTED,
                id,
                0,
                0,
                &mask,
            )?;
            c.clear_area(false, id, 0, 0, 0, 0)?;
            Ok(())
        }
        pub fn show(
            &mut self,
            ctx: &egui::Context,
            grid: Option<Area>,
            pointer: Option<(i32, i32)>,
            traveling: Option<Traveling>,
            impact: Option<&Ripple>,
            outer: Option<&Wave>,
        ) -> Result<()> {
            self.crest(outer, impact)?;
            let traveling = traveling.map(|(point, mut style)| {
                style.height =
                    ((style.height as f32 * ctx.pixels_per_point()).round() as i32).clamp(16, 128);
                (point, style)
            });
            // The landing sprite uses 24-bit RGB. On other visuals and at
            // very large cursor scales, retain just the animated sprite.
            let combined = impact
                .filter(|_| self.rgb24 && traveling.is_some_and(|(_, style)| style.height <= 68));
            self.landing(combined, traveling)?;
            if let Some(((x, y), style)) = traveling {
                if combined.is_none() {
                    self.sprite(x, y, style)?;
                }
            } else {
                self.restore_cursor();
            }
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
    impl Drop for Overlay {
        fn drop(&mut self) {
            self.restore_cursor();
        }
    }
}
#[cfg(target_os = "linux")]
pub use native::{clip, Overlay};

#[cfg(not(target_os = "linux"))]
#[derive(Default)]
pub struct Overlay {
    texture: Option<egui::TextureHandle>,
    glass: Option<egui::TextureHandle>,
    #[cfg(any(target_os = "macos", windows))]
    hidden: bool,
}

// Balance one change to this UI thread's cursor display count. Other
// applications keep their own system cursor settings.
#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn ShowCursor(show: i32) -> i32;
}

#[cfg(target_os = "macos")]
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGMainDisplayID() -> u32;
    fn CGDisplayHideCursor(display: u32) -> i32;
    fn CGDisplayShowCursor(display: u32) -> i32;
}
#[cfg(any(target_os = "macos", windows))]
impl Drop for Overlay {
    fn drop(&mut self) {
        self.restore_cursor();
    }
}
#[cfg(not(target_os = "linux"))]
impl Overlay {
    pub fn new() -> Result<Self> {
        Ok(Self::default())
    }
    pub fn restore_cursor(&mut self) {
        #[cfg(windows)]
        if self.hidden {
            unsafe {
                ShowCursor(1);
            }
            self.hidden = false;
        }
        #[cfg(target_os = "macos")]
        if self.hidden && unsafe { CGDisplayShowCursor(CGMainDisplayID()) } == 0 {
            self.hidden = false;
        }
    }
    pub fn sample(&self, point: (i32, i32), screen: Area) -> Ripple {
        let area @ Area(x, y, w, h) = Ripple::bounds(point, screen);
        #[cfg(target_os = "macos")]
        if !unsafe { CGPreflightScreenCaptureAccess() } {
            return Ripple::new(point, area, Vec::new());
        }
        let pixels = screenshots::Screen::all()
            .ok()
            .and_then(|screens| screens.into_iter().find(|s| s.display_info.is_primary))
            .and_then(|screen| {
                #[cfg(windows)]
                let image = screen.capture_area_ignore_area_check(x, y, w as u32, h as u32);
                #[cfg(not(windows))]
                let image = screen.capture_area(x, y, w as u32, h as u32);
                image.ok()
            })
            .and_then(|shot| {
                image::RgbaImage::from_raw(shot.width(), shot.height(), shot.into_raw())
            })
            .map(|shot| {
                image::imageops::resize(
                    &shot,
                    w as u32,
                    h as u32,
                    image::imageops::FilterType::Nearest,
                )
                .into_raw()
            })
            .unwrap_or_default();
        Ripple::new(point, area, pixels)
    }
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        grid: Option<Area>,
        pointer: Option<(i32, i32)>,
        traveling: Option<Traveling>,
        impact: Option<&Ripple>,
        outer: Option<&Wave>,
    ) -> Result<()> {
        use egui::*;
        #[cfg(any(target_os = "macos", windows))]
        if traveling.is_some() && !self.hidden {
            #[cfg(target_os = "macos")]
            {
                self.hidden = unsafe { CGDisplayHideCursor(CGMainDisplayID()) } == 0;
            }
            #[cfg(windows)]
            {
                unsafe {
                    ShowCursor(0);
                }
                self.hidden = true;
            }
        } else if traveling.is_none() {
            self.restore_cursor();
        }
        if outer.is_none() {
            self.glass = None;
        }
        if impact.is_none() {
            self.texture = None;
        }
        if grid.is_none()
            && pointer.is_none()
            && traveling.is_none()
            && impact.is_none()
            && outer.is_none()
        {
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
                if let Some(wave) = outer {
                    // Batch the sparse tiles into one texture upload. No full
                    // display-sized RGBA buffer is needed for the wave.
                    const COLS: usize = 20;
                    let mut locations = Vec::new();
                    let mut pixels = Vec::new();
                    let stride = COLS * TILE * 4;
                    let _ = wave.tiles(impact, |x, y, tile| {
                        let index = locations.len();
                        let (u, v) = ((index % COLS) * TILE, (index / COLS) * TILE);
                        if u == 0 {
                            pixels.resize(pixels.len() + stride * TILE, 0);
                        }
                        for (r, line) in tile.as_chunks::<{ TILE * 4 }>().0.iter().enumerate() {
                            let begin = (v + r) * stride + u * 4;
                            pixels[begin..begin + line.len()].copy_from_slice(line);
                        }
                        locations.push((x, y, u, v));
                        Ok(())
                    });
                    if !locations.is_empty() {
                        let size = [COLS * TILE, pixels.len() / stride];
                        let image = ColorImage::from_rgba_premultiplied(size, &pixels);
                        let texture = if let Some(texture) = self.glass.as_mut() {
                            texture.set(image, TextureOptions::NEAREST);
                            texture
                        } else {
                            self.glass.insert(ctx.load_texture(
                                "glass",
                                image,
                                TextureOptions::NEAREST,
                            ))
                        };
                        let uv = |u: usize, v: usize| {
                            pos2(u as f32 / size[0] as f32, v as f32 / size[1] as f32)
                        };
                        for (x, y, u, v) in locations {
                            let at = pos(wave.area.0 + x, wave.area.1 + y);
                            p.image(
                                texture.id(),
                                Rect::from_min_size(at, Vec2::splat(TILE as f32 / scale)),
                                Rect::from_min_max(uv(u, v), uv(u + TILE, v + TILE)),
                                Color32::WHITE,
                            );
                        }
                    }
                }
                if let Some(wave) = impact {
                    let Area(x, y, w, h) = wave.area;
                    let pixels = wave.frame(wave.phase());
                    let image =
                        ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels);
                    let texture = if let Some(texture) = self.texture.as_mut() {
                        texture.set(image, TextureOptions::LINEAR);
                        texture
                    } else {
                        self.texture.insert(ctx.load_texture(
                            "ripple",
                            image,
                            TextureOptions::LINEAR,
                        ))
                    };
                    p.image(
                        texture.id(),
                        Rect::from_min_max(pos(x, y), pos(x + w, y + h)),
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE,
                    );
                }
                if let Some(((x, y), style)) = traveling {
                    let tip = pos(x, y);
                    let [r, g, b] = ACTIVE_POINTER;
                    cursor_runs(style.height, style.happy, |x, y, w, bright| {
                        p.rect_filled(
                            Rect::from_min_size(tip + vec2(x as f32, y as f32), vec2(w as f32, 1.)),
                            0,
                            if bright {
                                Color32::from_rgb(r, g, b)
                            } else {
                                ink
                            },
                        );
                    });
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
    fn pointer_keeps_its_full_size_and_hotspot_through_the_click() {
        for phase in [None, Some(0.), Some(0.4), Some(1.)] {
            let style = CursorStyle::new(phase);
            assert_eq!(style.height, 38);
            assert_eq!(style.happy, phase == Some(0.4));
            let mut tip = false;
            cursor_runs(style.height, style.happy, |x, y, w, _| {
                assert!(w > 0);
                tip |= x == 0 && y == 0;
            });
            assert!(tip);
        }
    }
    #[test]
    fn mascot_has_visible_eyes_and_tip() {
        let mut sprite = [[None; 35]; 38];
        cursor_runs(38, false, |x, y, w, light| {
            sprite[y as usize][x as usize..(x + w) as usize].fill(Some(light));
        });
        assert_eq!(sprite[0][0], Some(false));
        assert_eq!(sprite[1][0], Some(false));
        assert_eq!(sprite[13][7], Some(false));
        assert_eq!(sprite[15][13], Some(false));
        assert_eq!(sprite[14][10], Some(true));
        assert_eq!(sprite[37][34], None);
    }
    #[test]
    fn precise_grid() {
        let a = Area(0, 0, 1366, 768);
        assert!(!a.contains((-200, 0)));
        assert!(!a.contains((1600, 200)));
        assert!(!a.contains((100, 768)));
        assert!(a.contains((1365, 767)));
        assert_eq!(a.cell(9).0 + a.cell(9).2, 1366);
        assert_eq!(a.cell(5).cell(2).center(), (682, 298));
    }
}
