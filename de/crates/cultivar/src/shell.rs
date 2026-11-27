//! cultivar shell: wallpaper, menu bar, window manager, dock, AppGrid, animations, notifications.
use crate::bundle::Bundle;
use crate::app_grid::{self, Entry, AppGrid, Outcome};
use seed::{icons, settings, theme, App, Canvas, Color, Event, Rect, Request, Shortcut};
use std::any::Any;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const MENU_H: i32 = 30;
pub const TITLE_H: i32 = 32;
const ICON: i32 = 64;
const GAP: i32 = 14;
const SEP: i32 = 22; // extra space between cultivarOS apps and external apps in the dock
const TOAST_TIME: Duration = Duration::from_millis(2500);
const CORNER: i32 = 12;
const LAUNCH_MS: u64 = 560;
const MOVE_MS: u64 = 260;
const LIFT: f32 = 46.0; // how far a launching icon levitates above the dock

fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Where and how a window is drawn: top-left, content scale, uniform frame scale, opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Geo {
    x: f32,
    y: f32,
    s: f32,
    k: f32,
    a: f32,
}

impl Geo {
    fn lerp(a: Geo, b: Geo, t: f32) -> Geo {
        Geo { x: lerp(a.x, b.x, t), y: lerp(a.y, b.y, t), s: lerp(a.s, b.s, t), k: lerp(a.k, b.k, t), a: lerp(a.a, b.a, t) }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Then {
    Nothing,
    Minimize,
}

enum Motion {
    None,
    Move { from: Geo, to: Geo, start: u64, then: Then },
    /// The dock icon levitates, then grows into the window.
    Launch { icon: Canvas, from: Rect, start: u64 },
}

struct Win {
    id: u32,
    app: Box<dyn App>,
    builtin: String,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    s: f32, // content scale at rest (1.0 normally, larger when zoomed)
    title: String,
    crashed: Option<String>,
    minimized: bool,
    zoomed: bool,
    restore: (i32, i32),
    motion: Motion,
}

impl Win {
    fn fw(&self) -> i32 {
        (self.w as f32 * self.s).round() as i32
    }
    fn fh(&self) -> i32 {
        (self.h as f32 * self.s).round() as i32 + TITLE_H
    }
    fn rect(&self) -> Rect {
        Rect::new(self.x, self.y, self.fw(), self.fh())
    }
    fn rest(&self) -> Geo {
        Geo { x: self.x as f32, y: self.y as f32, s: self.s, k: 1.0, a: 1.0 }
    }
}

fn eff_geo(w: &Win, now: u64) -> Geo {
    match &w.motion {
        Motion::Move { from, to, start, .. } => Geo::lerp(*from, *to, ease_in_out(now.saturating_sub(*start) as f32 / MOVE_MS as f32)),
        _ => w.rest(),
    }
}

#[derive(Debug, PartialEq)]
pub enum Action {
    None,
    /// The user clicked a dock item that must be launched as a separate process.
    LaunchExternal(usize),
}

/// A launching icon drawn above everything else.
struct Overlay {
    icon: Canvas,
    cx: f32,
    cy: f32,
    size: f32,
    alpha: u8,
    shadow: u8,
}

pub struct Shell {
    pub w: u32,
    pub h: u32,
    pub clock_text: String,
    bundles: Vec<Bundle>,
    home: PathBuf,
    wins: Vec<Win>, // last = top
    drag: Option<(u32, i32, i32)>,
    next_id: u32,
    icon_cache: HashMap<String, Canvas>, // built-in app id -> rendered dock icon
    ext_icons: HashMap<usize, Canvas>,   // dock index -> icon supplied by the host (dock size)
    ext_icons_large: HashMap<usize, Canvas>, // same, AppGrid size
    logo: Canvas,
    pad_icon: Canvas,
    app_grid: Option<AppGrid>,
    toast: Option<(String, Instant)>,
    screenshot: Option<Vec<u8>>,
    wall: Option<((String, u32, u32, bool, u32), Canvas)>, // cached wallpaper and what it was drawn for
    pointer: (i32, i32),
    dock_shown: bool, // fullscreen auto-hide: revealed by the bottom edge, kept while the pointer is over the dock
    epoch: Instant,
    fixed_ms: Option<u64>,
    anim_override: Option<bool>,
}

/// Run `f` on a window's app; a panic marks that window as crashed instead of taking down cultivar.
fn guarded<T>(w: &mut Win, f: impl FnOnce(&mut Box<dyn App>) -> T) -> Option<T> {
    if w.crashed.is_some() {
        return None;
    }
    match catch_unwind(AssertUnwindSafe(|| f(&mut w.app))) {
        Ok(v) => Some(v),
        Err(p) => {
            w.crashed = Some(panic_message(&p));
            None
        }
    }
}

fn panic_message(p: &Box<dyn Any + Send>) -> String {
    if let Some(s) = p.downcast_ref::<&str>() {
        s.to_string()
    } else if let Some(s) = p.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown error".into()
    }
}

fn draw_crash_panel(c: &mut Canvas, title: &str, msg: &str) {
    c.fill(Color::rgb(253, 238, 236));
    let lines = [format!("{} stopped working", title), msg.chars().take(((c.w as i32 - 24) / 12).max(8) as usize).collect(), "Close this window to continue.".to_string()];
    for (i, l) in lines.iter().enumerate() {
        c.text(12, 16 + i as i32 * 26, l, 2, if i == 0 { Color::rgb(183, 28, 28) } else { Color::rgb(60, 40, 40) });
    }
}

/// Draw a window's frame (rounded, with title bar and buttons) at content scale `s`.
fn frame_canvas(w: &mut Win, active: bool, s: f32) -> Canvas {
    let (bw, bh) = ((w.w as f32 * s).round().max(1.0) as u32, (w.h as f32 * s).round().max(1.0) as u32);
    let mut body = Canvas::new(w.w, w.h);
    body.fill(theme::bg());
    if guarded(w, |a| a.draw(&mut body)).is_none() {
        draw_crash_panel(&mut body, &w.title, w.crashed.as_deref().unwrap_or(""));
    }
    let body = if bw != w.w || bh != w.h { body.scaled(bw, bh) } else { body };
    let (fw, fh) = (bw as i32, bh as i32 + TITLE_H);
    let mut f = Canvas::new(fw as u32, fh as u32);
    f.rrect(Rect::new(0, 0, fw, fh), CORNER, theme::bg());
    let bar = if active { theme::panel() } else { theme::bg().lerp(theme::panel(), 0.5) };
    f.rrect_opts(Rect::new(0, 0, fw, TITLE_H), CORNER, bar, true);
    let cy = TITLE_H / 2;
    let dots = if active { [Color::rgb(255, 95, 87), Color::rgb(254, 188, 46), Color::rgb(40, 200, 64)] } else { [theme::border(); 3] };
    for (i, col) in dots.iter().enumerate() {
        f.circle(18 + i as i32 * 20, cy, 6, *col);
    }
    let tw = Rect::new(70, 0, (fw - 90).max(10), TITLE_H);
    let shown: String = w.title.chars().take((tw.w / 12).max(1) as usize).collect();
    f.text_center(tw, &shown, 2, if active { theme::text() } else { theme::text_dim() });
    f.fill_rect(Rect::new(0, TITLE_H - 1, fw, 1), theme::border());
    f.blit(&body, 0, TITLE_H);
    f.erase_outside_rrect(CORNER);
    f.rrect_stroke(Rect::new(0, 0, fw, fh), CORNER, theme::border());
    f
}

impl Shell {
    pub fn new(w: u32, h: u32, bundles: Vec<Bundle>, home: PathBuf, clock_text: &str) -> Self {
        settings::load_from(&home.join(".cultivaros/settings.txt"));
        Shell {
            w,
            h,
            clock_text: clock_text.into(),
            bundles: crate::bundle::dock_order(bundles),
            home,
            wins: vec![],
            drag: None,
            next_id: 1,
            icon_cache: HashMap::new(),
            ext_icons: HashMap::new(),
            ext_icons_large: HashMap::new(),
            logo: icons::logo(20),
            pad_icon: icons::app_icon("app_grid", ICON as u32).unwrap_or_else(|| Canvas::new(ICON as u32, ICON as u32)),
            app_grid: None,
            toast: None,
            screenshot: None,
            wall: None,
            pointer: (0, 0),
            dock_shown: false,
            epoch: Instant::now(),
            fixed_ms: None,
            anim_override: None,
        }
    }

    // ---- time and animation state ---------------------------------------------------------
    fn now_ms(&self) -> u64 {
        self.fixed_ms.unwrap_or_else(|| self.epoch.elapsed().as_millis() as u64)
    }

    /// Freeze the animation clock (tests and scripted demos).
    pub fn set_fixed_time_ms(&mut self, t: Option<u64>) {
        self.fixed_ms = t;
    }

    /// Override the user's animation setting for this shell.
    pub fn set_animations(&mut self, on: Option<bool>) {
        self.anim_override = on;
    }

    fn animations_on(&self) -> bool {
        self.anim_override.unwrap_or_else(settings::animations)
    }

    fn tick(&mut self) {
        let now = self.now_ms();
        for w in &mut self.wins {
            let done = match &w.motion {
                Motion::Move { start, then, .. } if now >= start + MOVE_MS => Some(*then),
                Motion::Launch { start, .. } if now >= start + LAUNCH_MS => Some(Then::Nothing),
                _ => None,
            };
            if let Some(then) = done {
                if then == Then::Minimize {
                    w.minimized = true;
                }
                w.motion = Motion::None;
            }
        }
    }

    /// True while any window animation is running (hosts should redraw every frame).
    pub fn animating(&mut self) -> bool {
        self.tick();
        self.wins.iter().any(|w| !matches!(w.motion, Motion::None))
    }

    /// Resize the desktop (the host window changed size). Closes AppGrid, whose layout is fixed.
    pub fn resize(&mut self, w: u32, h: u32) {
        self.w = w.max(320);
        self.h = h.max(240);
        self.app_grid = None;
        for i in 0..self.wins.len() {
            if self.wins[i].zoomed {
                let t = self.zoom_target(&self.wins[i]);
                let w = &mut self.wins[i];
                (w.x, w.y, w.s) = (t.x.round() as i32, t.y.round() as i32, t.s);
            }
        }
    }

    /// Give an external bundle a real icon (RGBA, straight alpha). Hosts should pass 192 px:
    /// it is scaled down to the dock (64) and AppGrid (96) sizes. Bad indexes are ignored.
    pub fn set_external_icon(&mut self, index: usize, icon: Canvas) {
        if index >= self.bundles.len() || icon.w == 0 || icon.w != icon.h {
            return;
        }
        let fit = |c: &Canvas, size: u32| -> Canvas {
            if c.w == size {
                c.clone()
            } else if c.w > size && c.w % size == 0 {
                c.downscale(c.w / size)
            } else {
                c.resized_nearest(size)
            }
        };
        self.ext_icons.insert(index, fit(&icon, ICON as u32));
        self.ext_icons_large.insert(index, fit(&icon, app_grid::ICON as u32));
    }

    /// Index of the first external bundle, when cultivarOS apps come before it.
    fn sep_index(&self) -> Option<usize> {
        let first_ext = self.bundles.iter().position(|b| b.builtin.is_none())?;
        if first_ext > 0 { Some(first_ext) } else { None }
    }

    // ---- queries --------------------------------------------------------------------------
    pub fn window_count(&self) -> usize {
        self.wins.len()
    }

    pub fn crashed_count(&self) -> usize {
        self.wins.iter().filter(|w| w.crashed.is_some()).count()
    }

    pub fn app_grid_open(&self) -> bool {
        self.app_grid.is_some()
    }

    pub fn is_minimized(&self, id: u32) -> bool {
        self.wins.iter().any(|w| w.id == id && w.minimized)
    }

    pub fn is_zoomed(&self, id: u32) -> bool {
        self.wins.iter().any(|w| w.id == id && w.zoomed)
    }

    pub fn window_scale(&self, id: u32) -> Option<f32> {
        self.wins.iter().find(|w| w.id == id).map(|w| w.s)
    }

    pub fn close_all(&mut self) {
        self.wins.clear();
        self.drag = None;
    }

    /// Index of the focused window: the topmost one that isn't minimized.
    fn focused(&self) -> Option<usize> {
        self.wins.iter().rposition(|w| !w.minimized)
    }

    pub fn focused_title(&self) -> Option<&str> {
        self.focused().map(|i| self.wins[i].title.as_str())
    }

    /// Show a short message at the top right.
    pub fn notify(&mut self, text: &str) {
        self.toast = Some((text.to_string(), Instant::now()));
    }

    pub fn toast_text(&self) -> Option<&str> {
        self.toast.as_ref().filter(|(_, t)| t.elapsed() < TOAST_TIME).map(|(s, _)| s.as_str())
    }

    /// PNG of the last screenshot taken with the screenshot shortcut, once.
    pub fn take_screenshot(&mut self) -> Option<Vec<u8>> {
        self.screenshot.take()
    }

    /// Top-left of a window's content area, for tests and scripted demos.
    pub fn content_origin(&self, id: u32) -> Option<(i32, i32)> {
        self.wins.iter().find(|w| w.id == id).map(|w| (w.x, w.y + TITLE_H))
    }

    // ---- dock geometry -------------------------------------------------------------------
    fn dock_bg(&self) -> Rect {
        let n = self.bundles.len() as i32;
        let w = (n + 1) * ICON + (n + 2) * GAP + if self.sep_index().is_some() { SEP } else { 0 }; // +1 slot: AppGrid
        let h = ICON + GAP * 2;
        Rect::new((self.w as i32 - w) / 2, self.h as i32 - h - 12, w, h)
    }
    /// The AppGrid button at the left end of the dock.
    pub fn app_grid_button(&self) -> Rect {
        let bg = self.dock_bg();
        Rect::new(bg.x + GAP, bg.y + GAP, ICON, ICON)
    }
    pub fn dock_icon(&self, i: usize) -> Rect {
        let bg = self.dock_bg();
        let shift = match self.sep_index() {
            Some(k) if i >= k => SEP,
            _ => 0,
        };
        Rect::new(bg.x + GAP + (i as i32 + 1) * (ICON + GAP) + shift, bg.y + GAP, ICON, ICON)
    }

    /// A zoomed (fullscreen) focused window hides the dock until the pointer reaches the bottom edge.
    fn fullscreen(&self) -> bool {
        self.focused().map_or(false, |i| self.wins[i].zoomed && matches!(self.wins[i].motion, Motion::None))
    }
    fn dock_visible(&self) -> bool {
        !self.fullscreen() || self.dock_shown
    }

    fn dock_target_rect(&self, w: &Win) -> Rect {
        match self.bundles.iter().position(|b| b.builtin.as_deref() == Some(w.builtin.as_str())) {
            Some(i) => self.dock_icon(i),
            None => self.app_grid_button(),
        }
    }

    /// The small, faded geometry a window shrinks into (and grows out of) at its dock icon.
    fn dock_geo(&self, w: &Win) -> Geo {
        let r = self.dock_target_rect(w);
        let k = ICON as f32 / (w.fw() as f32).max(1.0);
        let fh = w.fh() as f32 * k;
        Geo { x: r.x as f32, y: r.y as f32 + (ICON as f32 - fh) / 2.0, s: w.s, k, a: 0.0 }
    }

    fn zoom_target(&self, w: &Win) -> Geo {
        let (sw, sh) = (self.w as f32, self.h as f32);
        let avail_h = sh - MENU_H as f32 - TITLE_H as f32;
        let s = (sw / w.w as f32).min(avail_h / w.h as f32).clamp(1.0, 6.0);
        Geo { x: (sw - w.w as f32 * s) / 2.0, y: MENU_H as f32, s, k: 1.0, a: 1.0 }
    }

    // ---- windows -------------------------------------------------------------------------
    pub fn open_app(&mut self, app: Box<dyn App>, builtin: &str, x: i32, y: i32) -> u32 {
        let (w, h) = app.size();
        let id = self.next_id;
        self.next_id += 1;
        let title = app.title();
        let y = y.max(MENU_H + 4);
        self.wins.push(Win { id, app, builtin: builtin.into(), x, y, w, h, s: 1.0, title, crashed: None, minimized: false, zoomed: false, restore: (x, y), motion: Motion::None });
        id
    }

    /// Open a built-in app by id at (x, y). `None` if there is no such built-in.
    pub fn open_at(&mut self, builtin: &str, x: i32, y: i32) -> Option<u32> {
        let app = cultivar_apps::create(builtin, &self.home)?;
        Some(self.open_app(app, builtin, x, y))
    }

    fn cascade(&self) -> (i32, i32) {
        let n = self.wins.len() as i32;
        (90 + (n * 34) % 300, 60 + (n * 30) % 200)
    }

    /// Open a file with the built-in app that handles it, or say that none does.
    pub fn open_file_path(&mut self, path: &Path) {
        let (x, y) = self.cascade();
        match cultivar_apps::open_file(path, &self.home) {
            Some((id, app)) => {
                self.open_app(app, id, x, y);
            }
            None => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.notify(&format!("No app can open {}", name));
            }
        }
    }

    fn begin_launch(&mut self, id: u32, from: Rect) {
        if !self.animations_on() {
            return;
        }
        let now = self.now_ms();
        let Some(i) = self.wins.iter().position(|w| w.id == id) else { return };
        let icon = self.wins[i].builtin.clone();
        let icon = icons::app_icon(&icon, ICON as u32).unwrap_or_else(|| app_grid::fallback_icon(&self.wins[i].title).resized_nearest(ICON as u32));
        self.wins[i].motion = Motion::Launch { icon, from, start: now };
    }

    fn open_bundle(&mut self, i: usize) -> Action {
        let b = self.bundles[i].clone();
        if let Some(id) = &b.builtin {
            // a minimized window of this app comes back instead of opening another one
            if let Some(idx) = self.wins.iter().rposition(|w| w.minimized && &w.builtin == id) {
                self.restore(idx);
                return Action::None;
            }
            let (x, y) = self.cascade();
            if let Some(win) = self.open_at(id, x, y) {
                self.begin_launch(win, self.dock_icon(i));
                return Action::None;
            }
        }
        Action::LaunchExternal(i)
    }

    fn raise(&mut self, id: u32) {
        if let Some(p) = self.wins.iter().position(|w| w.id == id) {
            let w = self.wins.remove(p);
            self.wins.push(w);
        }
    }

    fn start_move(&mut self, idx: usize, to: Geo, then: Then) {
        let now = self.now_ms();
        let from = eff_geo(&self.wins[idx], now);
        if self.animations_on() {
            self.wins[idx].motion = Motion::Move { from, to, start: now, then };
        } else {
            self.wins[idx].motion = Motion::None;
            if then == Then::Minimize {
                self.wins[idx].minimized = true;
            }
        }
    }

    /// Shrink a window into its dock icon. Clicking the app's dock icon brings it back.
    pub fn minimize(&mut self, id: u32) {
        let Some(i) = self.wins.iter().position(|w| w.id == id) else { return };
        if self.wins[i].minimized {
            return;
        }
        let to = self.dock_geo(&self.wins[i]);
        self.start_move(i, to, Then::Minimize);
    }

    fn restore(&mut self, idx: usize) {
        let id = self.wins[idx].id;
        let from = self.dock_geo(&self.wins[idx]);
        self.wins[idx].minimized = false;
        self.raise(id);
        let i = self.wins.len() - 1;
        if self.animations_on() {
            let now = self.now_ms();
            let to = self.wins[i].rest();
            self.wins[i].motion = Motion::Move { from, to, start: now, then: Then::Nothing };
        }
    }

    /// Green button: fill the screen (the dock hides), or go back to the previous size.
    pub fn toggle_zoom(&mut self, id: u32) {
        let Some(i) = self.wins.iter().position(|w| w.id == id) else { return };
        let now = self.now_ms();
        let from = eff_geo(&self.wins[i], now);
        let to = if self.wins[i].zoomed {
            let (rx, ry) = self.wins[i].restore;
            Geo { x: rx as f32, y: ry as f32, s: 1.0, k: 1.0, a: 1.0 }
        } else {
            self.wins[i].restore = (self.wins[i].x, self.wins[i].y);
            self.zoom_target(&self.wins[i])
        };
        let w = &mut self.wins[i];
        w.zoomed = !w.zoomed;
        (w.x, w.y, w.s) = (to.x.round() as i32, to.y.round() as i32, to.s);
        if self.animations_on() {
            self.wins[i].motion = Motion::Move { from, to, start: now, then: Then::Nothing };
        } else {
            self.wins[i].motion = Motion::None;
        }
    }

    fn title_button(w: &Win, x: i32, y: i32) -> Option<usize> {
        (0..3).find(|i| {
            let (cx, cy) = (w.x + 18 + *i as i32 * 20, w.y + TITLE_H / 2);
            (x - cx).pow(2) + (y - cy).pow(2) <= 8 * 8
        })
    }

    // ---- AppGrid -----------------------------------------------------------------------
    fn app_grid_entries(&self) -> Vec<Entry> {
        self.bundles
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let icon = b
                    .builtin
                    .as_ref()
                    .and_then(|id| icons::app_icon(id, app_grid::ICON as u32))
                    .or_else(|| self.ext_icons_large.get(&i).cloned())
                    .unwrap_or_else(|| app_grid::fallback_icon(&b.name));
                Entry { index: i, name: b.name.clone(), icon }
            })
            .collect()
    }

    pub fn open_app_grid(&mut self) {
        let backdrop = self.render_desktop().blurred(12).blurred(8);
        self.app_grid = Some(AppGrid::new(self.w as i32, self.h as i32, backdrop, self.app_grid_entries()));
    }

    fn app_grid_event(&mut self, e: &Event) -> Action {
        let out = match self.app_grid.as_mut() {
            Some(lp) => lp.event(e),
            None => return Action::None,
        };
        match out {
            Outcome::None => Action::None,
            Outcome::Close => {
                self.app_grid = None;
                Action::None
            }
            Outcome::Launch(i) => {
                self.app_grid = None;
                self.open_bundle(i)
            }
        }
    }

    // ---- events --------------------------------------------------------------------------
    pub fn event(&mut self, e: &Event) -> Action {
        self.tick();
        match *e {
            Event::Move(x, y) | Event::Down(x, y) | Event::Up(x, y) => {
                self.pointer = (x, y);
                if y >= self.h as i32 - 10 {
                    self.dock_shown = true;
                } else if !self.dock_bg().contains(x, y) {
                    self.dock_shown = false;
                }
            }
            _ => {}
        }
        match *e {
            Event::Shortcut(Shortcut::Screenshot) => {
                let png = self.render().to_png(); // taken before the toast is shown
                self.screenshot = Some(png);
                self.notify("Screenshot captured");
                return Action::None;
            }
            Event::Shortcut(Shortcut::Launcher) => {
                if self.app_grid.is_some() {
                    self.app_grid = None;
                } else {
                    self.open_app_grid();
                }
                return Action::None;
            }
            _ => {}
        }
        if self.app_grid.is_some() {
            return self.app_grid_event(e);
        }
        match *e {
            Event::Move(x, y) => {
                if let Some((id, dx, dy)) = self.drag {
                    let (sw, sh) = (self.w as i32, self.h as i32);
                    if let Some(w) = self.wins.iter_mut().find(|w| w.id == id) {
                        let fw = w.fw();
                        w.x = (x - dx).clamp(-fw + 80, sw - 80);
                        w.y = (y - dy).clamp(MENU_H, sh - TITLE_H);
                        w.restore = (w.x, w.y);
                    }
                } else {
                    self.forward_pointer(e);
                }
                Action::None
            }
            Event::Down(x, y) => {
                if self.dock_visible() {
                    for i in 0..self.bundles.len() {
                        if self.dock_icon(i).contains(x, y) {
                            return self.open_bundle(i);
                        }
                    }
                    if self.app_grid_button().contains(x, y) {
                        self.open_app_grid();
                        return Action::None;
                    }
                }
                let hit = self.wins.iter().rev().find(|w| !w.minimized && w.rect().contains(x, y)).map(|w| w.id);
                if let Some(id) = hit {
                    self.raise(id);
                    let w = self.wins.last().unwrap();
                    if y < w.y + TITLE_H {
                        match Self::title_button(w, x, y) {
                            Some(0) => {
                                self.wins.pop();
                            }
                            Some(1) => self.minimize(id),
                            Some(2) => self.toggle_zoom(id),
                            _ => {
                                if !w.zoomed {
                                    self.drag = Some((id, x - w.x, y - w.y));
                                }
                            }
                        }
                    } else {
                        self.forward_pointer(e);
                    }
                }
                Action::None
            }
            Event::Up(..) => {
                self.drag = None;
                self.forward_pointer(e);
                Action::None
            }
            Event::Scroll(x, y, dy) => {
                // goes to the window under the pointer, whether or not it is focused
                if let Some(i) = self.wins.iter().rposition(|w| !w.minimized && w.rect().contains(x, y)) {
                    let w = &self.wins[i];
                    let rel = Event::Scroll(((x - w.x) as f32 / w.s) as i32, ((y - w.y - TITLE_H) as f32 / w.s) as i32, dy);
                    self.deliver(i, &rel);
                }
                Action::None
            }
            Event::Char(_) | Event::Key(_) => {
                self.deliver_focused(e);
                Action::None
            }
            Event::Shortcut(s) => {
                self.shortcut(s);
                Action::None
            }
        }
    }

    /// Next/previous window, skipping minimized ones.
    fn cycle(&mut self, forward: bool) {
        if self.wins.iter().filter(|w| !w.minimized).count() < 2 {
            return;
        }
        for _ in 0..self.wins.len() {
            if forward {
                let w = self.wins.pop().unwrap();
                self.wins.insert(0, w);
            } else {
                let w = self.wins.remove(0);
                self.wins.push(w);
            }
            if !self.wins.last().unwrap().minimized {
                break;
            }
        }
    }

    fn shortcut(&mut self, s: Shortcut) {
        match s {
            Shortcut::CloseWindow => {
                if let Some(i) = self.focused() {
                    self.wins.remove(i);
                }
            }
            Shortcut::NextWindow => self.cycle(true),
            Shortcut::PrevWindow => self.cycle(false),
            Shortcut::Copy | Shortcut::Cut | Shortcut::Paste | Shortcut::SelectAll | Shortcut::Save => self.deliver_focused(&Event::Shortcut(s)),
            _ => {}
        }
    }

    fn deliver_focused(&mut self, e: &Event) {
        if let Some(i) = self.focused() {
            self.deliver(i, e);
        }
    }

    /// Send an event to window `i`, then honour anything the app asked the desktop to do.
    fn deliver(&mut self, i: usize, e: &Event) {
        let req = guarded(&mut self.wins[i], |a| {
            a.event(e);
            a.take_request()
        })
        .flatten();
        if let Some(Request::OpenFile(p)) = req {
            self.open_file_path(&p);
        }
    }

    /// Send a pointer event to the focused window with window-relative (unscaled) coordinates.
    fn forward_pointer(&mut self, e: &Event) {
        if self.drag.is_some() {
            return;
        }
        let Some(i) = self.focused() else { return };
        let w = &self.wins[i];
        let map = |x: i32, y: i32| (((x - w.x) as f32 / w.s).round() as i32, ((y - w.y - TITLE_H) as f32 / w.s).round() as i32);
        let rel = match *e {
            Event::Down(x, y) => {
                let (a, b) = map(x, y);
                Event::Down(a, b)
            }
            Event::Move(x, y) => {
                let (a, b) = map(x, y);
                Event::Move(a, b)
            }
            Event::Up(x, y) => {
                let (a, b) = map(x, y);
                Event::Up(a, b)
            }
            other => other,
        };
        self.deliver(i, &rel);
    }

    // ---- rendering -----------------------------------------------------------------------
    fn icon_color(name: &str) -> Color {
        app_grid::tile_color(name)
    }

    /// Paint the chosen wallpaper; it is rendered once per (name, size, theme) and then reused.
    fn paint_wallpaper(&mut self, c: &mut Canvas) {
        let a = theme::accent();
        let key = (settings::wallpaper(), self.w, self.h, theme::dark(), ((a.r as u32) << 16) | ((a.g as u32) << 8) | a.b as u32);
        if self.wall.as_ref().map_or(true, |(k, _)| *k != key) {
            let img = seed::wallpaper::render(&key.0, self.w, self.h);
            self.wall = Some((key, img));
        }
        if let Some((_, img)) = &self.wall {
            c.px.copy_from_slice(&img.px);
        }
    }

    /// Geometry of a window that is mid-launch, plus the floating icon drawn with it.
    fn launch_geo(w: &Win, icon: &Canvas, from: Rect, start: u64, now: u64, overlays: &mut Vec<Overlay>) -> Option<Geo> {
        let p = (now.saturating_sub(start) as f32 / LAUNCH_MS as f32).clamp(0.0, 1.0);
        let lifted_cy = from.y as f32 - LIFT + ICON as f32 / 2.0;
        let cx0 = from.x as f32 + ICON as f32 / 2.0;
        if p < 0.3 {
            // levitate: the icon rises out of the dock and grows slightly
            let e = ease_out(p / 0.3);
            overlays.push(Overlay { icon: icon.clone(), cx: cx0, cy: lerp(from.y as f32 + ICON as f32 / 2.0, lifted_cy, e), size: ICON as f32 * (1.0 + 0.12 * e), alpha: 255, shadow: (70.0 * e) as u8 });
            return None;
        }
        // fly to the window position while growing; the window fades in as the icon fades out
        let q = (p - 0.3) / 0.7;
        let e = ease_in_out(q);
        let (fw, fh) = (w.fw() as f32, w.fh() as f32);
        let k = lerp(ICON as f32 / fw.max(1.0), 1.0, e);
        let (tx, ty) = (w.x as f32 + fw / 2.0, w.y as f32 + fh / 2.0);
        let (cx, cy) = (lerp(cx0, tx, e), lerp(lifted_cy, ty, e));
        let g = Geo { x: cx - fw * k / 2.0, y: cy - fh * k / 2.0, s: w.s, k, a: (q * 1.6).min(1.0) };
        let fade = 1.0 - (q * 1.8).min(1.0);
        if fade > 0.0 {
            overlays.push(Overlay { icon: icon.clone(), cx, cy, size: (fw * k).max(ICON as f32 * 1.12), alpha: (fade * 255.0) as u8, shadow: 0 });
        }
        Some(g)
    }

    fn render_desktop(&mut self) -> Canvas {
        self.tick();
        let now = self.now_ms();
        let mut c = Canvas::new(self.w, self.h);
        self.paint_wallpaper(&mut c);

        let focus = self.focused();
        let mut overlays: Vec<Overlay> = vec![];
        let mut launching: Vec<Rect> = vec![];
        for i in 0..self.wins.len() {
            let active = Some(i) == focus;
            let g = {
                let w = &self.wins[i];
                if w.minimized && matches!(w.motion, Motion::None) {
                    continue;
                }
                match &w.motion {
                    Motion::None => w.rest(),
                    Motion::Move { .. } => eff_geo(w, now),
                    Motion::Launch { icon, from, start } => {
                        launching.push(*from);
                        match Self::launch_geo(w, icon, *from, *start, now, &mut overlays) {
                            Some(g) => g,
                            None => continue,
                        }
                    }
                }
            };
            let w = &mut self.wins[i];
            if let Some(t) = guarded(w, |a| a.title()) {
                w.title = t;
            }
            let mut f = frame_canvas(w, active, g.s);
            if (g.k - 1.0).abs() > 0.002 {
                f = f.scaled((f.w as f32 * g.k).round().max(1.0) as u32, (f.h as f32 * g.k).round().max(1.0) as u32);
            }
            let (px, py) = (g.x.round() as i32, g.y.round() as i32);
            if g.a > 0.4 {
                c.shadow(Rect::new(px, py, f.w as i32, f.h as i32), CORNER);
            }
            if g.a >= 0.999 {
                c.blit(&f, px, py);
            } else {
                c.blit_alpha(&f, px, py, (g.a.clamp(0.0, 1.0) * 255.0) as u8);
            }
        }

        // menu bar
        let bar = if theme::dark() { Color::rgba(17, 22, 36, 222) } else { Color::rgba(255, 255, 255, 215) };
        c.fill_rect(Rect::new(0, 0, self.w as i32, MENU_H), bar);
        c.fill_rect(Rect::new(0, MENU_H - 1, self.w as i32, 1), Color::rgba(0, 0, 0, if theme::dark() { 70 } else { 28 }));
        c.blit(&self.logo, 10, (MENU_H - 20) / 2);
        c.text(38, (MENU_H - 14) / 2, "cultivarOS", 2, theme::text());
        if let Some(t) = focus.map(|i| self.wins[i].title.clone()) {
            let shown: String = t.chars().take(((self.w as i32 - 400) / 12).max(4) as usize).collect();
            c.text(38 + 12 * 12 + 12, (MENU_H - 14) / 2, &shown, 2, theme::accent_dark());
        }
        let cw = Canvas::text_width(&self.clock_text, 2);
        c.text(self.w as i32 - cw - 16, (MENU_H - 14) / 2, &self.clock_text, 2, theme::text());

        // dock
        if self.dock_visible() {
            let bg = self.dock_bg();
            c.rrect(bg, 24, if theme::dark() { Color::rgba(28, 36, 60, 170) } else { Color::rgba(255, 255, 255, 135) });
            c.rrect_stroke(bg, 24, if theme::dark() { Color::rgba(120, 140, 200, 60) } else { Color::rgba(255, 255, 255, 190) });
            let pad = self.app_grid_button();
            c.blit(&self.pad_icon, pad.x, pad.y);
            if let Some(k) = self.sep_index() {
                let x = self.dock_icon(k).x - GAP / 2 - SEP / 2 - 1;
                c.fill_rect(Rect::new(x, bg.y + 12, 2, bg.h - 24), Color::rgba(0, 0, 0, 55));
            }
            for i in 0..self.bundles.len() {
                let r = self.dock_icon(i);
                if launching.contains(&r) {
                    continue; // this icon is floating above the dock right now
                }
                let (name, builtin) = (self.bundles[i].name.clone(), self.bundles[i].builtin.clone());
                let icon = builtin.as_ref().and_then(|id| {
                    if !self.icon_cache.contains_key(id) {
                        self.icon_cache.insert(id.clone(), icons::app_icon(id, ICON as u32)?);
                    }
                    self.icon_cache.get(id)
                });
                match icon {
                    Some(img) => c.blit(img, r.x, r.y),
                    None if self.ext_icons.contains_key(&i) => c.blit(&self.ext_icons[&i], r.x, r.y),
                    None => {
                        // external bundle without a supplied icon: coloured tile with two letters
                        c.rrect(r, 14, Self::icon_color(&name));
                        let mut ch = name.chars();
                        let abbr: String = ch.next().into_iter().flat_map(|f| f.to_uppercase()).chain(ch.next().into_iter().flat_map(|f| f.to_lowercase())).collect();
                        c.text_center(r, &abbr, 3, theme::WHITE);
                    }
                }
                if let Some(id) = &builtin {
                    if self.wins.iter().any(|w| &w.builtin == id) {
                        c.circle(r.x + r.w / 2, r.y + r.h + 7, 2, theme::text());
                    }
                }
            }
        }

        // icons in flight, above everything
        for o in overlays {
            let sz = o.size.round().max(1.0) as u32;
            let (x, y) = ((o.cx - sz as f32 / 2.0).round() as i32, (o.cy - sz as f32 / 2.0).round() as i32);
            if o.shadow > 0 {
                c.ellipse(o.cx.round() as i32, y + sz as i32 + 8, (sz as f32 * 0.32) as i32, 5, 0.0, Color::rgba(0, 0, 0, o.shadow));
            }
            c.blit_alpha(&o.icon.scaled(sz, sz), x, y, o.alpha);
        }
        c
    }

    pub fn render(&mut self) -> Canvas {
        let mut c = self.render_desktop();
        if let Some(lp) = &self.app_grid {
            lp.draw(&mut c);
        }
        if self.toast.as_ref().is_some_and(|(_, t)| t.elapsed() >= TOAST_TIME) {
            self.toast = None;
        }
        if let Some((text, _)) = &self.toast {
            let tw = Canvas::text_width(text, 2);
            let r = Rect::new(self.w as i32 - tw - 52, MENU_H + 10, tw + 36, 34);
            c.rrect(r, 17, if theme::dark() { Color::rgba(232, 237, 250, 235) } else { Color::rgba(30, 38, 32, 228) });
            c.text(r.x + 18, r.y + 10, text, 2, if theme::dark() { Color::rgb(17, 22, 36) } else { Color::rgb(255, 255, 255) });
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seed::Key;
    use std::cell::RefCell;
    use std::fs;
    use std::rc::Rc;

    struct Probe(Rc<RefCell<Vec<Event>>>);
    impl App for Probe {
        fn title(&self) -> String {
            "Probe".into()
        }
        fn size(&self) -> (u32, u32) {
            (200, 100)
        }
        fn draw(&mut self, c: &mut Canvas) {
            c.fill(Color::rgb(1, 2, 3));
        }
        fn event(&mut self, e: &Event) {
            self.0.borrow_mut().push(*e);
        }
    }

    /// Asks the desktop to open a file the first time it gets an event.
    struct Opener(Option<PathBuf>);
    impl App for Opener {
        fn title(&self) -> String {
            "Opener".into()
        }
        fn size(&self) -> (u32, u32) {
            (100, 60)
        }
        fn draw(&mut self, _: &mut Canvas) {}
        fn event(&mut self, _: &Event) {}
        fn take_request(&mut self) -> Option<Request> {
            self.0.take().map(Request::OpenFile)
        }
    }

    struct Panicker;
    impl App for Panicker {
        fn title(&self) -> String {
            "Panicker".into()
        }
        fn size(&self) -> (u32, u32) {
            (160, 80)
        }
        fn draw(&mut self, _: &mut Canvas) {
            panic!("draw exploded");
        }
        fn event(&mut self, _: &Event) {
            panic!("event exploded");
        }
    }

    fn bundle(name: &str, builtin: Option<&str>) -> Bundle {
        Bundle { path: PathBuf::from(name), name: name.into(), id: name.into(), version: "1".into(), exe: None, builtin: builtin.map(String::from) }
    }
    /// A shell with a frozen clock and animations off, so tests are deterministic.
    fn shell() -> Shell {
        let mut s = Shell::new(1000, 700, vec![bundle("Calc", Some("calc")), bundle("Outsider", None)], std::env::temp_dir(), "12:00");
        s.set_fixed_time_ms(Some(0));
        s.set_animations(Some(false));
        s
    }
    fn probe(s: &mut Shell, x: i32, log: &Rc<RefCell<Vec<Event>>>) -> u32 {
        s.open_app(Box::new(Probe(log.clone())), "probe", x, 100)
    }
    fn click(s: &mut Shell, x: i32, y: i32) {
        s.event(&Event::Down(x, y));
        s.event(&Event::Up(x, y));
    }
    /// Screen position of a title-bar button (0 close, 1 minimize, 2 zoom) of window `id`.
    fn button(s: &Shell, id: u32, n: i32) -> (i32, i32) {
        let (x, y) = s.content_origin(id).unwrap();
        (x + 18 + n * 20, y - TITLE_H / 2)
    }

    #[test]
    fn dock_click_opens_builtin_and_flags_external() {
        let mut s = shell();
        let r = s.dock_icon(0);
        assert_eq!(s.event(&Event::Down(r.x + 5, r.y + 5)), Action::None);
        assert_eq!(s.window_count(), 1);
        assert_eq!(s.focused_title(), Some("Calc"));
        let r = s.dock_icon(1);
        assert_eq!(s.event(&Event::Down(r.x + 5, r.y + 5)), Action::LaunchExternal(1));
        assert_eq!(s.window_count(), 1);
    }

    #[test]
    fn pointer_is_window_relative_and_keys_go_to_focus() {
        let log = Rc::new(RefCell::new(vec![]));
        let mut s = shell();
        let id = probe(&mut s, 100, &log);
        let (ox, oy) = s.content_origin(id).unwrap();
        s.event(&Event::Down(ox + 7, oy + 9));
        s.event(&Event::Char('a'));
        assert_eq!(*log.borrow(), vec![Event::Down(7, 9), Event::Char('a')]);
    }

    #[test]
    fn click_raises_and_close_button_closes() {
        let log = Rc::new(RefCell::new(vec![]));
        let mut s = shell();
        let a = s.open_app(Box::new(Probe(log.clone())), "a", 50, 80);
        let b = s.open_app(Box::new(Probe(log.clone())), "b", 400, 80);
        assert_eq!(s.wins.last().unwrap().builtin, "b");
        let (ox, oy) = s.content_origin(a).unwrap();
        s.event(&Event::Down(ox + 10, oy + 10));
        assert_eq!(s.wins.last().unwrap().builtin, "a");
        let (cx, cy) = button(&s, a, 0);
        s.event(&Event::Down(cx, cy));
        assert_eq!(s.window_count(), 1);
        assert_eq!(s.wins.last().unwrap().id, b);
    }

    #[test]
    fn dragging_title_moves_window_and_stays_on_screen() {
        let log = Rc::new(RefCell::new(vec![]));
        let mut s = shell();
        probe(&mut s, 100, &log);
        s.event(&Event::Down(250, 110));
        s.event(&Event::Move(300, 160));
        assert_eq!((s.wins[0].x, s.wins[0].y), (150, 150));
        s.event(&Event::Move(5000, 5000));
        assert!(s.wins[0].x < 1000 && s.wins[0].y < 700);
        s.event(&Event::Up(0, 0));
        s.event(&Event::Move(10, 10));
        assert!(s.wins[0].x > 100);
        assert!(log.borrow().iter().all(|e| !matches!(e, Event::Down(..))), "title drags must not reach the app");
    }

    #[test]
    fn dock_uses_real_icons_for_builtins_only() {
        let mut s = shell();
        let c = s.render();
        assert!(s.icon_cache.contains_key("calc"));
        assert_eq!(s.icon_cache.len(), 1, "external bundles keep the fallback tile");
        let r = s.dock_icon(0);
        assert_ne!(c.get(r.x, r.y).unwrap(), c.get(r.x + r.w / 2, r.y + 4).unwrap());
    }

    #[test]
    fn dock_separates_cultivaros_from_external_apps_and_has_a_app_grid_slot() {
        let s = shell();
        assert_eq!(s.dock_icon(1).x - s.dock_icon(0).x, ICON + GAP + SEP);
        assert_eq!(s.dock_icon(0).x - s.app_grid_button().x, ICON + GAP, "AppGrid slot comes first");
        let only = Shell::new(800, 600, vec![bundle("A", Some("calc")), bundle("B", Some("clock"))], std::env::temp_dir(), "");
        assert_eq!(only.dock_icon(1).x - only.dock_icon(0).x, ICON + GAP, "no separator without externals");
        let bg = s.dock_bg();
        assert!(bg.x > 0 && bg.x + bg.w < s.w as i32);
        assert_eq!(bg.x + bg.w / 2, s.w as i32 / 2);
    }

    #[test]
    fn host_supplied_icon_is_scaled_and_resize_works() {
        let mut s = shell();
        let mut red = Canvas::new(192, 192);
        red.fill(Color::rgb(250, 0, 0));
        s.set_external_icon(1, red.clone());
        s.set_external_icon(99, red);
        s.set_external_icon(1, Canvas::new(0, 0));
        assert_eq!((s.ext_icons[&1].w, s.ext_icons_large[&1].w), (64, 96));
        let c = s.render();
        let r = s.dock_icon(1);
        assert_eq!(c.get(r.x + r.w / 2, r.y + r.h / 2).unwrap(), Color::rgb(250, 0, 0));
        let mut odd = Canvas::new(100, 100);
        odd.fill(Color::rgb(0, 250, 0));
        s.set_external_icon(1, odd);
        assert_eq!((s.ext_icons[&1].w, s.ext_icons_large[&1].w), (64, 96));
        s.resize(640, 480);
        assert_eq!((s.render().w, s.render().h), (640, 480));
        s.resize(1, 1);
        assert_eq!((s.w, s.h), (320, 240));
    }

    #[test]
    fn renders_every_builtin_at_once() {
        let mut s = shell();
        for (i, id) in cultivar_apps::BUILTINS.iter().enumerate() {
            s.open_at(id, 20 + i as i32 * 40, 50 + i as i32 * 30).unwrap();
        }
        let c = s.render();
        assert_eq!((c.w, c.h), (1000, 700));
        assert_eq!(c.to_png()[..4], [0x89, b'P', b'N', b'G']);
    }

    // ---- window buttons and animations -------------------------------------------------

    #[test]
    fn yellow_button_minimizes_and_the_dock_icon_restores() {
        let mut s = shell();
        let r = s.dock_icon(0);
        click(&mut s, r.x + 5, r.y + 5); // open Calc
        let id = s.wins[0].id;
        assert_eq!(s.focused_title(), Some("Calc"));
        let (bx, by) = button(&s, id, 1);
        click(&mut s, bx, by);
        assert!(s.is_minimized(id));
        assert_eq!(s.focused_title(), None, "no visible window is focused");
        assert_eq!(s.window_count(), 1, "the window still exists");
        let (ox, oy) = s.content_origin(id).unwrap();
        click(&mut s, ox + 20, oy + 40); // where the window was: nothing there now
        assert!(s.is_minimized(id));
        click(&mut s, r.x + 5, r.y + 5); // dock icon brings it back instead of opening a second one
        assert!(!s.is_minimized(id));
        assert_eq!(s.window_count(), 1);
        assert_eq!(s.focused_title(), Some("Calc"));
    }

    #[test]
    fn green_button_zooms_to_fullscreen_maps_clicks_and_restores() {
        let log = Rc::new(RefCell::new(vec![]));
        let mut s = shell();
        let id = probe(&mut s, 100, &log); // 200x100 content
        let before = (s.wins[0].x, s.wins[0].y);
        let (gx, gy) = button(&s, id, 2);
        click(&mut s, gx, gy);
        assert!(s.is_zoomed(id));
        let sc = s.window_scale(id).unwrap();
        assert!((sc - 5.0).abs() < 0.01, "width-limited zoom: {}", sc);
        assert_eq!((s.wins[0].x, s.wins[0].y), (0, MENU_H), "fills the screen below the menu bar");
        log.borrow_mut().clear();
        click(&mut s, 500, MENU_H + TITLE_H + 250); // centre of the zoomed content
        assert_eq!(log.borrow()[0], Event::Down(100, 50), "clicks are mapped back to app coordinates");
        // dragging a zoomed window is not allowed
        let w0 = (s.wins[0].x, s.wins[0].y);
        s.event(&Event::Down(300, MENU_H + 10));
        s.event(&Event::Move(400, 200));
        s.event(&Event::Up(400, 200));
        assert_eq!((s.wins[0].x, s.wins[0].y), w0);
        // green again: back to the old size and place
        click(&mut s, 18 + 40, MENU_H + TITLE_H / 2);
        assert!(!s.is_zoomed(id));
        assert_eq!(s.window_scale(id), Some(1.0));
        assert_eq!((s.wins[0].x, s.wins[0].y), before);
        let c = s.render(); // zoomed and normal states both render
        assert_eq!(c.w, 1000);
    }

    #[test]
    fn fullscreen_hides_the_dock_until_the_pointer_reaches_the_bottom() {
        let log = Rc::new(RefCell::new(vec![]));
        let mut s = shell();
        let id = probe(&mut s, 100, &log);
        let (gx, gy) = button(&s, id, 2);
        click(&mut s, gx, gy);
        let r = s.dock_icon(0);
        click(&mut s, r.x + 5, r.y + 5);
        assert_eq!(s.window_count(), 1, "dock is hidden: the click went to the window");
        s.event(&Event::Move(500, 698)); // pointer at the bottom edge reveals the dock
        click(&mut s, r.x + 5, r.y + 5);
        assert_eq!(s.window_count(), 2, "dock opened Calc");
        assert_ne!(s.focused_title(), Some("Probe"));
    }

    #[test]
    fn alt_tab_and_close_skip_minimized_windows() {
        let log = Rc::new(RefCell::new(vec![]));
        let mut s = shell();
        let (a, b, c) = (probe(&mut s, 10, &log), probe(&mut s, 300, &log), probe(&mut s, 600, &log));
        s.minimize(b);
        let top = |s: &Shell| s.wins[s.focused().unwrap()].id;
        assert_eq!(top(&s), c);
        s.event(&Event::Shortcut(Shortcut::NextWindow));
        assert_eq!(top(&s), a, "b is minimized, so Next goes c -> a");
        s.event(&Event::Shortcut(Shortcut::NextWindow));
        assert_eq!(top(&s), c);
        s.event(&Event::Shortcut(Shortcut::CloseWindow));
        s.event(&Event::Shortcut(Shortcut::CloseWindow));
        assert_eq!(s.window_count(), 1, "only the minimized window is left");
        assert!(s.is_minimized(b));
        s.event(&Event::Shortcut(Shortcut::CloseWindow)); // nothing visible to close
        assert_eq!(s.window_count(), 1);
    }

    #[test]
    fn minimize_animation_runs_then_hides_the_window() {
        let log = Rc::new(RefCell::new(vec![]));
        let mut s = shell();
        s.set_animations(Some(true));
        let id = probe(&mut s, 100, &log);
        let rest = s.render();
        let (bx, by) = button(&s, id, 1);
        click(&mut s, bx, by);
        assert!(s.animating() && !s.is_minimized(id), "still shrinking");
        s.set_fixed_time_ms(Some(MOVE_MS / 2));
        let mid = s.render();
        assert_ne!(mid.px, rest.px, "mid-animation frame differs");
        assert!(s.animating());
        s.set_fixed_time_ms(Some(MOVE_MS + 5));
        assert!(!s.animating());
        assert!(s.is_minimized(id));
    }

    #[test]
    fn zoom_animation_interpolates_between_sizes() {
        let log = Rc::new(RefCell::new(vec![]));
        let mut s = shell();
        s.set_animations(Some(true));
        let id = probe(&mut s, 100, &log);
        let (gx, gy) = button(&s, id, 2);
        click(&mut s, gx, gy);
        assert!(s.animating());
        let now = MOVE_MS / 2;
        s.set_fixed_time_ms(Some(now));
        let g = eff_geo(&s.wins[0], now);
        assert!(g.s > 1.5 && g.s < 4.5 && g.x > 0.0 && g.x < 100.0, "halfway: {:?}", g);
        s.set_fixed_time_ms(Some(MOVE_MS + 1));
        assert!(!s.animating());
        assert!((s.window_scale(id).unwrap() - 5.0).abs() < 0.01);
    }

    #[test]
    fn launch_animation_levitates_grows_and_finishes() {
        let mut s = shell();
        s.set_animations(Some(true));
        let r = s.dock_icon(0);
        let idle = s.render();
        click(&mut s, r.x + 5, r.y + 5);
        assert_eq!(s.window_count(), 1);
        assert!(s.animating(), "launch animation started");
        // phase 1: the icon is above the dock and the window is not visible yet
        s.set_fixed_time_ms(Some(LAUNCH_MS * 3 / 20));
        let lift = s.render();
        let above = (r.x + r.w / 2, r.y - 30);
        assert_ne!(lift.get(above.0, above.1), idle.get(above.0, above.1), "icon floats above its dock slot");
        assert_ne!(lift.get(r.x + r.w / 2, r.y + 32), idle.get(r.x + r.w / 2, r.y + 32), "the dock slot is empty while the icon is away");
        // phase 2: window growing, still animating
        s.set_fixed_time_ms(Some(LAUNCH_MS * 3 / 5));
        let grow = s.render();
        assert_ne!(grow.px, lift.px);
        assert!(s.animating());
        // done: window at rest, dock icon back
        s.set_fixed_time_ms(Some(LAUNCH_MS + 10));
        let done = s.render();
        assert!(!s.animating());
        assert_eq!(done.get(r.x + 2, r.y + 20), idle.get(r.x + 2, r.y + 20).map(|c| c).or(done.get(r.x + 2, r.y + 20)));
        assert_eq!(s.focused_title(), Some("Calc"));
    }

    #[test]
    fn animations_off_means_no_motion_at_all() {
        let mut s = shell(); // animations off
        let r = s.dock_icon(0);
        click(&mut s, r.x + 5, r.y + 5);
        assert!(!s.animating());
        let id = s.wins[0].id;
        let (gx, gy) = button(&s, id, 2);
        click(&mut s, gx, gy);
        assert!(!s.animating() && s.is_zoomed(id));
        let (bx, by) = (button(&s, id, 1).0, MENU_H + TITLE_H / 2);
        let _ = (bx, by);
    }

    // ---- AppGrid --------------------------------------------------------------------

    #[test]
    fn app_grid_opens_from_dock_and_shortcut_filters_and_launches() {
        let mut s = shell();
        let p = s.app_grid_button();
        s.event(&Event::Down(p.x + 5, p.y + 5));
        assert!(s.app_grid_open());
        let plain = shell().render_desktop();
        assert_ne!(s.render().px, plain.px, "AppGrid dims and blurs the desktop");
        s.event(&Event::Shortcut(Shortcut::Launcher));
        assert!(!s.app_grid_open());
        s.event(&Event::Shortcut(Shortcut::Launcher));
        for ch in "ca".chars() {
            s.event(&Event::Char(ch));
        }
        assert_eq!(s.event(&Event::Key(Key::Enter)), Action::None);
        assert!(!s.app_grid_open());
        assert_eq!(s.focused_title(), Some("Calc"), "Enter launched the first match");
    }

    #[test]
    fn app_grid_captures_input_and_reports_external_launches() {
        let log = Rc::new(RefCell::new(vec![]));
        let mut s = shell();
        probe(&mut s, 100, &log);
        s.event(&Event::Shortcut(Shortcut::Launcher));
        s.event(&Event::Char('x'));
        s.event(&Event::Key(Key::Backspace));
        assert!(log.borrow().is_empty(), "windows get no input while AppGrid is open");
        for ch in "outs".chars() {
            s.event(&Event::Char(ch));
        }
        assert_eq!(s.event(&Event::Key(Key::Enter)), Action::LaunchExternal(1));
        s.event(&Event::Shortcut(Shortcut::Launcher));
        s.event(&Event::Key(Key::Escape));
        assert!(!s.app_grid_open());
        s.event(&Event::Shortcut(Shortcut::Launcher));
        s.resize(900, 600);
        assert!(!s.app_grid_open());
    }

    // ---- shortcuts, scrolling, requests, crashes, screenshots -----------------------

    #[test]
    fn window_shortcuts_close_and_cycle() {
        let log = Rc::new(RefCell::new(vec![]));
        let mut s = shell();
        let (a, b, c) = (probe(&mut s, 10, &log), probe(&mut s, 300, &log), probe(&mut s, 600, &log));
        let top = |s: &Shell| s.wins.last().unwrap().id;
        assert_eq!(top(&s), c);
        s.event(&Event::Shortcut(Shortcut::NextWindow));
        assert_eq!(top(&s), b);
        s.event(&Event::Shortcut(Shortcut::NextWindow));
        assert_eq!(top(&s), a);
        s.event(&Event::Shortcut(Shortcut::PrevWindow));
        assert_eq!(top(&s), b);
        s.event(&Event::Shortcut(Shortcut::CloseWindow));
        assert_eq!(s.window_count(), 2);
        s.event(&Event::Shortcut(Shortcut::CloseWindow));
        s.event(&Event::Shortcut(Shortcut::CloseWindow));
        s.event(&Event::Shortcut(Shortcut::CloseWindow));
        s.event(&Event::Shortcut(Shortcut::NextWindow));
        assert_eq!(s.window_count(), 0);
    }

    #[test]
    fn edit_shortcuts_go_to_the_focused_app_only() {
        let (la, lb) = (Rc::new(RefCell::new(vec![])), Rc::new(RefCell::new(vec![])));
        let mut s = shell();
        probe(&mut s, 10, &la);
        probe(&mut s, 400, &lb);
        for sc in [Shortcut::Copy, Shortcut::Cut, Shortcut::Paste, Shortcut::SelectAll, Shortcut::Save] {
            s.event(&Event::Shortcut(sc));
        }
        assert_eq!(lb.borrow().len(), 5);
        assert!(la.borrow().is_empty());
    }

    #[test]
    fn scroll_goes_to_the_window_under_the_pointer_without_raising_it() {
        let (la, lb) = (Rc::new(RefCell::new(vec![])), Rc::new(RefCell::new(vec![])));
        let mut s = shell();
        let a = probe(&mut s, 10, &la);
        probe(&mut s, 500, &lb);
        let (ox, oy) = s.content_origin(a).unwrap();
        s.event(&Event::Scroll(ox + 5, oy + 7, 3));
        assert_eq!(*la.borrow(), vec![Event::Scroll(5, 7, 3)]);
        assert!(lb.borrow().is_empty());
        assert_ne!(s.wins.last().unwrap().id, a, "scrolling must not change focus");
        s.event(&Event::Scroll(990, 690, 1));
    }

    #[test]
    fn app_requests_open_files_with_the_right_app_or_a_message() {
        let d = std::env::temp_dir().join(format!("shell-req-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("note.txt"), "hello").unwrap();
        fs::write(d.join("pic.png"), "x").unwrap();
        let mut s = shell();
        s.open_app(Box::new(Opener(Some(d.join("note.txt")))), "opener", 20, 60);
        s.event(&Event::Char('a'));
        assert_eq!(s.window_count(), 2);
        assert_eq!(s.focused_title(), Some("Sprout - note.txt"));
        s.open_app(Box::new(Opener(Some(d.join("pic.png")))), "opener", 20, 60);
        s.event(&Event::Char('a'));
        assert_eq!(s.window_count(), 3, "no app for .png: nothing opens");
        assert_eq!(s.toast_text(), Some("No app can open pic.png"));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn a_crashing_app_is_contained() {
        let log = Rc::new(RefCell::new(vec![]));
        let mut s = shell();
        probe(&mut s, 10, &log);
        s.open_app(Box::new(Panicker), "panicker", 300, 100);
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        s.event(&Event::Char('x'));
        let c = s.render();
        std::panic::set_hook(hook);
        assert_eq!(s.crashed_count(), 1);
        assert_eq!((c.w, c.h), (1000, 700));
        s.event(&Event::Char('y'));
        let id = s.wins[0].id;
        let (ox, oy) = s.content_origin(id).unwrap();
        s.event(&Event::Down(ox + 3, oy + 3));
        s.event(&Event::Char('z'));
        assert!(log.borrow().contains(&Event::Char('z')));
        s.event(&Event::Shortcut(Shortcut::CloseWindow));
        assert_eq!(s.crashed_count(), 1);
        s.event(&Event::Shortcut(Shortcut::CloseWindow));
        assert_eq!(s.crashed_count(), 0);
        assert_eq!(s.window_count(), 0);
    }

    #[test]
    fn a_panic_during_draw_only_marks_that_window() {
        let mut s = shell();
        s.open_app(Box::new(Panicker), "panicker", 100, 100);
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let c = s.render();
        std::panic::set_hook(hook);
        assert_eq!(s.crashed_count(), 1);
        assert_eq!(c.w, 1000);
    }

    #[test]
    fn screenshot_shortcut_captures_a_png_once_and_shows_a_toast() {
        let mut s = shell();
        assert!(s.take_screenshot().is_none());
        s.event(&Event::Shortcut(Shortcut::Screenshot));
        assert_eq!(s.toast_text(), Some("Screenshot captured"));
        let png = s.take_screenshot().unwrap();
        assert_eq!(&png[..4], &[0x89, b'P', b'N', b'G']);
        assert!(s.take_screenshot().is_none());
        let with_toast = s.render();
        assert_ne!(with_toast.px, shell().render().px, "toast is drawn");
    }

    #[test]
    fn open_file_path_for_missing_file_says_so() {
        let mut s = shell();
        s.open_file_path(Path::new("/definitely/missing.txt"));
        assert_eq!(s.window_count(), 0);
        assert_eq!(s.toast_text(), Some("No app can open missing.txt"));
    }
}
