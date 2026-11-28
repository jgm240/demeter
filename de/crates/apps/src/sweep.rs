//! Sweep: minesweeper. Click to dig; turn on Flag mode (or press F) to mark mines.
use crate::kit::{self, HEAD};
use seed::{theme, ui, App, Canvas, Color, Event, Rect};

pub const N: usize = 9;
pub const MINES: usize = 10;
const CELL: i32 = 36;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Playing,
    Won,
    Lost,
}

pub struct Sweep {
    mine: [[bool; N]; N],
    open: [[bool; N]; N],
    flag: [[bool; N]; N],
    placed: bool,
    pub state: State,
    pub flag_mode: bool,
    seed: u64,
}

impl Sweep {
    pub fn new() -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        Sweep::with_seed(seed)
    }

    pub fn with_seed(seed: u64) -> Self {
        Sweep { mine: [[false; N]; N], open: [[false; N]; N], flag: [[false; N]; N], placed: false, state: State::Playing, flag_mode: false, seed: seed | 1 }
    }

    fn rnd(&mut self) -> usize {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 11) as usize
    }

    /// Mines are placed on the first dig, never on or next to it, so you cannot lose at once.
    fn place(&mut self, sx: usize, sy: usize) {
        let mut n = 0;
        while n < MINES {
            let (x, y) = (self.rnd() % N, self.rnd() % N);
            let near = (x as i32 - sx as i32).abs() <= 1 && (y as i32 - sy as i32).abs() <= 1;
            if !self.mine[y][x] && !near {
                self.mine[y][x] = true;
                n += 1;
            }
        }
        self.placed = true;
    }

    pub fn count(&self, x: usize, y: usize) -> u8 {
        let mut n = 0;
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if (dx, dy) != (0, 0) && nx >= 0 && ny >= 0 && (nx as usize) < N && (ny as usize) < N && self.mine[ny as usize][nx as usize] {
                    n += 1;
                }
            }
        }
        n
    }

    pub fn dig(&mut self, x: usize, y: usize) {
        if self.state != State::Playing || self.flag[y][x] || self.open[y][x] {
            return;
        }
        if !self.placed {
            self.place(x, y);
        }
        if self.mine[y][x] {
            self.state = State::Lost;
            self.open[y][x] = true;
            return;
        }
        let mut stack = vec![(x, y)];
        while let Some((cx, cy)) = stack.pop() {
            if self.open[cy][cx] || self.flag[cy][cx] {
                continue;
            }
            self.open[cy][cx] = true;
            if self.count(cx, cy) == 0 {
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                        if nx >= 0 && ny >= 0 && (nx as usize) < N && (ny as usize) < N {
                            stack.push((nx as usize, ny as usize));
                        }
                    }
                }
            }
        }
        let safe_left = (0..N).flat_map(|y| (0..N).map(move |x| (x, y))).filter(|&(x, y)| !self.mine[y][x] && !self.open[y][x]).count();
        if safe_left == 0 {
            self.state = State::Won;
        }
    }

    pub fn toggle_flag(&mut self, x: usize, y: usize) {
        if self.state == State::Playing && !self.open[y][x] {
            self.flag[y][x] = !self.flag[y][x];
        }
    }

    pub fn flags(&self) -> usize {
        self.flag.iter().flatten().filter(|f| **f).count()
    }

    pub fn is_mine(&self, x: usize, y: usize) -> bool {
        self.mine[y][x]
    }
    pub fn is_open(&self, x: usize, y: usize) -> bool {
        self.open[y][x]
    }
    pub fn is_flagged(&self, x: usize, y: usize) -> bool {
        self.flag[y][x]
    }

    fn origin(&self, w: i32) -> (i32, i32) {
        ((w - N as i32 * CELL) / 2, HEAD + 14)
    }
}

impl Default for Sweep {
    fn default() -> Self {
        Self::new()
    }
}

impl App for Sweep {
    fn title(&self) -> String {
        "Sweep".into()
    }
    fn size(&self) -> (u32, u32) {
        (380, 470)
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        let chip = match self.state {
            State::Playing => format!("{} mines left", (MINES as i32 - self.flags() as i32).max(0)),
            State::Won => "You won!".to_string(),
            State::Lost => "Boom".to_string(),
        };
        kit::header(c, "Sweep", &chip);
        let (ox, oy) = self.origin(c.w as i32);
        for y in 0..N {
            for x in 0..N {
                let r = Rect::new(ox + x as i32 * CELL + 1, oy + y as i32 * CELL + 1, CELL - 2, CELL - 2);
                let revealed = self.open[y][x] || (self.state == State::Lost && self.mine[y][x]);
                c.rrect(r, 8, if revealed { theme::surface() } else { theme::accent_soft() });
                if !revealed {
                    c.rrect_stroke(r, 8, theme::border());
                }
                if self.flag[y][x] && !revealed {
                    c.line(r.x + 12, r.y + 8, r.x + 12, r.y + 26, 2, theme::text());
                    c.fill_rect(Rect::new(r.x + 13, r.y + 8, 12, 8), Color::rgb(214, 69, 65));
                } else if revealed && self.mine[y][x] {
                    c.circle(r.x + r.w / 2, r.y + r.h / 2, 8, Color::rgb(60, 60, 60));
                } else if revealed {
                    let n = self.count(x, y);
                    if n > 0 {
                        let col = [Color::rgb(33, 150, 243), Color::rgb(67, 160, 71), Color::rgb(229, 57, 53), Color::rgb(94, 53, 177)][((n - 1) as usize).min(3)];
                        c.text_center(r, &n.to_string(), 2, col);
                    }
                }
            }
        }
        let by = oy + N as i32 * CELL + 14;
        ui::button(c, Rect::new(ox, by, 140, 34), if self.flag_mode { "Flag: on" } else { "Flag: off" }, self.flag_mode);
        ui::button(c, Rect::new(ox + 160, by, 140, 34), "New game", false);
    }
    fn event(&mut self, e: &Event) {
        match *e {
            Event::Down(px, py) => {
                let (ox, oy) = self.origin(self.size().0 as i32);
                let by = oy + N as i32 * CELL + 14;
                if Rect::new(ox, by, 140, 34).contains(px, py) {
                    self.flag_mode = !self.flag_mode;
                } else if Rect::new(ox + 160, by, 140, 34).contains(px, py) {
                    let s = self.rnd() as u64;
                    *self = Sweep::with_seed(s);
                } else if px >= ox && py >= oy {
                    let (x, y) = (((px - ox) / CELL) as usize, ((py - oy) / CELL) as usize);
                    if x < N && y < N {
                        if self.flag_mode || self.flag[y][x] && self.open[y][x] {
                            self.toggle_flag(x, y);
                        } else {
                            self.dig(x, y);
                        }
                    }
                }
            }
            Event::Char('f') | Event::Char('F') => self.flag_mode = !self.flag_mode,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_dig_is_always_safe_and_places_exactly_ten_mines() {
        for seed in 1..40 {
            let mut s = Sweep::with_seed(seed * 7919);
            s.dig(4, 4);
            assert_eq!(s.state, State::Playing, "seed {}", seed);
            let mines = (0..N).flat_map(|y| (0..N).map(move |x| (x, y))).filter(|&(x, y)| s.is_mine(x, y)).count();
            assert_eq!(mines, MINES);
            assert!(!s.is_mine(4, 4) && !s.is_mine(3, 3) && !s.is_mine(5, 5));
            assert!(s.is_open(4, 4));
        }
    }

    #[test]
    fn flags_block_digging_and_hitting_a_mine_loses() {
        let mut s = Sweep::with_seed(5);
        s.dig(0, 0);
        let (mx, my) = (0..N).flat_map(|y| (0..N).map(move |x| (x, y))).find(|&(x, y)| s.is_mine(x, y)).unwrap();
        s.toggle_flag(mx, my);
        s.dig(mx, my);
        assert_eq!(s.state, State::Playing, "a flagged cell is protected");
        assert_eq!(s.flags(), 1);
        s.toggle_flag(mx, my);
        s.dig(mx, my);
        assert_eq!(s.state, State::Lost);
        s.dig(1, 1);
        s.toggle_flag(1, 1);
        assert!(!s.is_flagged(1, 1), "nothing changes after the game ends");
    }

    #[test]
    fn digging_every_safe_cell_wins_and_the_ui_responds_to_clicks() {
        let mut s = Sweep::with_seed(11);
        s.dig(4, 4);
        for y in 0..N {
            for x in 0..N {
                if !s.is_mine(x, y) {
                    s.dig(x, y);
                }
            }
        }
        assert_eq!(s.state, State::Won);
        let mut c = Canvas::new(380, 470);
        s.draw(&mut c);
        let mut g = Sweep::with_seed(3);
        let (ox, oy) = ((380 - N as i32 * CELL) / 2, HEAD + 14);
        g.event(&Event::Char('f'));
        assert!(g.flag_mode);
        g.event(&Event::Down(ox + 5, oy + 5));
        assert!(g.is_flagged(0, 0));
        g.event(&Event::Char('F'));
        g.event(&Event::Down(ox + CELL * 4 + 5, oy + CELL * 4 + 5));
        assert!(g.is_open(4, 4));
        g.draw(&mut c);
        g.event(&Event::Down(ox + 170, oy + N as i32 * CELL + 20)); // New game
        assert!(!g.is_open(4, 4));
    }

    #[test]
    fn counts_neighbours() {
        let mut s = Sweep::with_seed(1);
        s.mine[0][1] = true;
        s.mine[1][0] = true;
        assert_eq!(s.count(0, 0), 2);
        assert_eq!(s.count(8, 8), 0);
    }
}
