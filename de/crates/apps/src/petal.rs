//! Petal: a small paint program (pen, eraser, 8 colours, 3 brush sizes).
use seed::{theme, ui, App, Canvas, Color, Event, Rect};

const SIDE: i32 = 92;
const ART_W: u32 = 392;
const ART_H: u32 = 372;
const PALETTE: [Color; 8] = [
    Color::rgb(30, 38, 32),
    Color::rgb(229, 57, 53),
    Color::rgb(251, 140, 0),
    Color::rgb(253, 216, 53),
    Color::rgb(76, 175, 80),
    Color::rgb(30, 136, 229),
    Color::rgb(142, 36, 170),
    Color::rgb(121, 85, 72),
];
const SIZES: [i32; 3] = [2, 6, 12];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Pen,
    Eraser,
}

pub struct Petal {
    pub art: Canvas,
    pub color: usize,
    pub size: usize,
    pub tool: Tool,
    last: Option<(i32, i32)>,
}

impl Petal {
    pub fn new() -> Self {
        let mut art = Canvas::new(ART_W, ART_H);
        art.fill(theme::WHITE);
        Petal { art, color: 0, size: 1, tool: Tool::Pen, last: None }
    }

    fn swatch(i: usize) -> Rect {
        Rect::new(8 + (i as i32 % 2) * 34, 8 + (i as i32 / 2) * 34, 30, 30)
    }
    fn size_btn(i: usize) -> Rect {
        Rect::new(8 + i as i32 * 24, 156, 22, 26)
    }
    fn tool_btn(i: i32) -> Rect {
        Rect::new(8, 196 + i * 34, 76, 28)
    }
    /// Top-left of the drawing surface inside the window.
    pub fn art_origin() -> (i32, i32) {
        (SIDE + 4, 4)
    }

    fn brush(&self) -> Color {
        if self.tool == Tool::Eraser { theme::WHITE } else { PALETTE[self.color] }
    }

    fn stroke_to(&mut self, x: i32, y: i32) {
        let (ox, oy) = Self::art_origin();
        let (ax, ay) = (x - ox, y - oy);
        let (px, py) = self.last.unwrap_or((ax, ay));
        let t = if self.tool == Tool::Eraser { SIZES[self.size] * 2 } else { SIZES[self.size] };
        let c = self.brush();
        self.art.line(px, py, ax, ay, t, c);
        self.last = Some((ax, ay));
    }

    pub fn clear(&mut self) {
        self.art.fill(theme::WHITE);
    }
}

impl Default for Petal {
    fn default() -> Self {
        Self::new()
    }
}

impl App for Petal {
    fn title(&self) -> String {
        "Petal".into()
    }
    fn size(&self) -> (u32, u32) {
        (SIDE as u32 + ART_W + 8, ART_H + 8)
    }

    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        ui::card(c, Rect::new(4, 4, SIDE - 4, c.h as i32 - 8));
        for (i, col) in PALETTE.iter().enumerate() {
            let r = Self::swatch(i);
            c.rrect(r, 9, *col);
            if i == self.color && self.tool == Tool::Pen {
                c.rrect_stroke(Rect::new(r.x - 3, r.y - 3, r.w + 6, r.h + 6), 11, theme::accent());
                c.rrect_stroke(Rect::new(r.x - 2, r.y - 2, r.w + 4, r.h + 4), 10, theme::accent());
            }
        }
        for i in 0..3 {
            let r = Self::size_btn(i);
            c.rrect(r, 8, if i == self.size { theme::accent_soft() } else { theme::panel() });
            c.circle(r.x + r.w / 2, r.y + r.h / 2, (SIZES[i] / 2).max(1), theme::text());
        }
        for (i, name) in ["Pen", "Eraser", "Clear"].iter().enumerate() {
            let r = Self::tool_btn(i as i32);
            let on = (i == 0 && self.tool == Tool::Pen) || (i == 1 && self.tool == Tool::Eraser);
            ui::button(c, r, name, on);
        }
        let (ox, oy) = Self::art_origin();
        c.blit(&self.art, ox, oy);
        c.rrect_stroke(Rect::new(ox - 1, oy - 1, ART_W as i32 + 2, ART_H as i32 + 2), 3, theme::border());
    }

    fn event(&mut self, e: &Event) {
        let (ox, oy) = Self::art_origin();
        let in_art = |x: i32, y: i32| Rect::new(ox, oy, ART_W as i32, ART_H as i32).contains(x, y);
        match *e {
            Event::Down(x, y) => {
                if in_art(x, y) {
                    self.last = None;
                    self.stroke_to(x, y);
                    return;
                }
                for i in 0..PALETTE.len() {
                    if Self::swatch(i).contains(x, y) {
                        self.color = i;
                        self.tool = Tool::Pen;
                    }
                }
                for i in 0..3 {
                    if Self::size_btn(i).contains(x, y) {
                        self.size = i;
                    }
                }
                if Self::tool_btn(0).contains(x, y) {
                    self.tool = Tool::Pen;
                } else if Self::tool_btn(1).contains(x, y) {
                    self.tool = Tool::Eraser;
                } else if Self::tool_btn(2).contains(x, y) {
                    self.clear();
                }
            }
            Event::Move(x, y) if self.last.is_some() => self.stroke_to(x, y),
            Event::Up(..) => self.last = None,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn px(p: &Petal, x: i32, y: i32) -> Color {
        p.art.get(x, y).unwrap()
    }
    #[test]
    fn draws_a_stroke_and_stops_on_release() {
        let mut p = Petal::new();
        let (ox, oy) = Petal::art_origin();
        p.event(&Event::Down(ox + 10, oy + 10));
        p.event(&Event::Move(ox + 50, oy + 10));
        assert_eq!(px(&p, 30, 10), PALETTE[0]);
        p.event(&Event::Up(ox + 50, oy + 10));
        p.event(&Event::Move(ox + 50, oy + 100)); // ignored: not drawing
        assert_eq!(px(&p, 50, 60), theme::WHITE);
    }
    #[test]
    fn colour_eraser_clear() {
        let mut p = Petal::new();
        let (ox, oy) = Petal::art_origin();
        let s = Petal::swatch(1);
        p.event(&Event::Down(s.x + 2, s.y + 2));
        p.event(&Event::Down(ox + 20, oy + 20));
        p.event(&Event::Up(0, 0));
        assert_eq!(px(&p, 20, 20), PALETTE[1]);
        let e = Petal::tool_btn(1);
        p.event(&Event::Down(e.x + 2, e.y + 2));
        p.event(&Event::Down(ox + 20, oy + 20));
        p.event(&Event::Up(0, 0));
        assert_eq!(px(&p, 20, 20), theme::WHITE);
        p.event(&Event::Down(ox + 40, oy + 40));
        p.event(&Event::Up(0, 0));
        let c = Petal::tool_btn(2);
        p.event(&Event::Down(c.x + 2, c.y + 2));
        assert!(p.art.px.chunks(4).all(|q| q[..3] == [255, 255, 255]));
    }
    #[test]
    fn strokes_clip_at_edges() {
        let mut p = Petal::new();
        let (ox, oy) = Petal::art_origin();
        p.event(&Event::Down(ox + 5, oy + 5));
        p.event(&Event::Move(ox - 500, oy + 900)); // far outside: must not panic
    }
}
