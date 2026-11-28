//! Snake: steer with the arrow keys, eat the red dots, do not bite yourself. Space pauses.
use crate::kit::{self, HEAD};
use seed::{theme, App, Canvas, Color, Event, Key, Rect};

pub const W: i32 = 20;
pub const H: i32 = 18;
const CELL: i32 = 22;
const STEP_MS: u64 = 130;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

pub struct Snake {
    pub body: Vec<(i32, i32)>, // head first
    pub dir: Dir,
    next: Dir,
    pub food: (i32, i32),
    pub score: u32,
    pub over: bool,
    pub paused: bool,
    last: u64,
    seed: u64,
    best: u32,
}

impl Snake {
    pub fn new() -> Self {
        Snake::with_seed(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1))
    }

    pub fn with_seed(seed: u64) -> Self {
        let mut s = Snake { body: vec![(8, 9), (7, 9), (6, 9)], dir: Dir::Right, next: Dir::Right, food: (0, 0), score: 0, over: false, paused: false, last: 0, seed: seed | 1, best: 0 };
        s.place_food();
        s
    }

    fn rnd(&mut self) -> u64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        self.seed >> 11
    }

    fn place_food(&mut self) {
        loop {
            let p = ((self.rnd() % W as u64) as i32, (self.rnd() % H as u64) as i32);
            if !self.body.contains(&p) {
                self.food = p;
                return;
            }
        }
    }

    pub fn turn(&mut self, d: Dir) {
        let opposite = matches!((self.dir, d), (Dir::Up, Dir::Down) | (Dir::Down, Dir::Up) | (Dir::Left, Dir::Right) | (Dir::Right, Dir::Left));
        if !opposite {
            self.next = d;
        }
    }

    /// Advance one step.
    pub fn step(&mut self) {
        if self.over {
            return;
        }
        self.dir = self.next;
        let (hx, hy) = self.body[0];
        let head = match self.dir {
            Dir::Up => (hx, hy - 1),
            Dir::Down => (hx, hy + 1),
            Dir::Left => (hx - 1, hy),
            Dir::Right => (hx + 1, hy),
        };
        let eating = head == self.food;
        let tail_leaves = if eating { 0 } else { 1 };
        let hits_self = self.body[..self.body.len() - tail_leaves].contains(&head);
        if head.0 < 0 || head.1 < 0 || head.0 >= W || head.1 >= H || hits_self {
            self.over = true;
            self.best = self.best.max(self.score);
            return;
        }
        self.body.insert(0, head);
        if eating {
            self.score += 1;
            self.place_food();
        } else {
            self.body.pop();
        }
    }

    pub fn restart(&mut self) {
        let best = self.best.max(self.score);
        let seed = self.rnd();
        *self = Snake::with_seed(seed);
        self.best = best;
    }
}

impl Default for Snake {
    fn default() -> Self {
        Self::new()
    }
}

impl App for Snake {
    fn title(&self) -> String {
        "Snake".into()
    }
    fn size(&self) -> (u32, u32) {
        ((W * CELL + 20) as u32, (H * CELL + HEAD + 20) as u32)
    }
    fn tick(&mut self, now: u64) -> bool {
        if self.last == 0 {
            self.last = now.max(1);
        }
        if !self.over && !self.paused {
            while now >= self.last + STEP_MS {
                self.last += STEP_MS;
                self.step();
            }
        } else {
            self.last = now.max(1);
        }
        !self.over && !self.paused
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        let chip = if self.over { format!("Game over: {}", self.score) } else if self.paused { "Paused".to_string() } else { format!("Score {}", self.score) };
        kit::header(c, "Snake", &chip);
        let field = Rect::new(10, HEAD + 4, W * CELL, H * CELL);
        c.rrect(field, 12, theme::surface());
        c.rrect_stroke(field, 12, theme::border());
        c.circle(field.x + self.food.0 * CELL + CELL / 2, field.y + self.food.1 * CELL + CELL / 2, CELL / 2 - 3, Color::rgb(229, 57, 53));
        for (i, (x, y)) in self.body.iter().enumerate() {
            let r = Rect::new(field.x + x * CELL + 2, field.y + y * CELL + 2, CELL - 4, CELL - 4);
            c.rrect(r, 6, if i == 0 { theme::accent_dark() } else { theme::accent() });
        }
        if self.over {
            c.text_center(field, "Press Enter to play again", 2, theme::text());
        }
    }
    fn event(&mut self, e: &Event) {
        match *e {
            Event::Key(Key::Up) => self.turn(Dir::Up),
            Event::Key(Key::Down) => self.turn(Dir::Down),
            Event::Key(Key::Left) => self.turn(Dir::Left),
            Event::Key(Key::Right) => self.turn(Dir::Right),
            Event::Char(' ') => self.paused = !self.paused && !self.over,
            Event::Key(Key::Enter) if self.over => self.restart(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_grows_on_food_and_cannot_reverse() {
        let mut s = Snake::with_seed(3);
        s.food = (9, 9);
        s.turn(Dir::Left); // reversing is ignored
        s.step();
        assert_eq!(s.body[0], (9, 9));
        assert_eq!((s.score, s.body.len()), (1, 4));
        assert_ne!(s.food, (9, 9));
        assert!(!s.body.contains(&s.food));
        s.turn(Dir::Up);
        s.step();
        assert_eq!(s.body[0], (9, 8));
    }

    #[test]
    fn walls_and_the_snakes_own_body_end_the_game() {
        let mut s = Snake::with_seed(3);
        for _ in 0..W {
            s.step();
        }
        assert!(s.over);
        let mut t = Snake::with_seed(3);
        t.body = vec![(5, 5), (5, 6), (6, 6), (6, 5), (6, 4), (5, 4), (4, 4)];
        t.dir = Dir::Up;
        t.next = Dir::Up;
        t.food = (0, 0);
        t.turn(Dir::Right);
        t.step(); // head to (6,5): part of the body
        assert!(t.over);
    }

    #[test]
    fn moving_into_the_tail_cell_is_fine_because_the_tail_moves_away() {
        let mut s = Snake::with_seed(3);
        s.body = vec![(5, 5), (6, 5), (6, 6), (5, 6)];
        s.dir = Dir::Left;
        s.next = Dir::Left;
        s.food = (0, 0);
        s.turn(Dir::Down);
        s.step();
        assert!(!s.over);
        assert_eq!(s.body[0], (5, 6));
    }

    #[test]
    fn ticks_pace_the_game_pause_and_restart() {
        let mut s = Snake::with_seed(9);
        assert!(s.tick(1000));
        let head = s.body[0];
        s.tick(1000 + STEP_MS * 3);
        assert_eq!(s.body[0].0, head.0 + 3, "three steps in three intervals");
        s.event(&Event::Char(' '));
        assert!(!s.tick(5000));
        let h2 = s.body[0];
        s.tick(9000);
        assert_eq!(s.body[0], h2, "nothing moves while paused");
        s.event(&Event::Char(' '));
        s.over = true;
        s.score = 7;
        let mut c = Canvas::new(460, 460);
        s.draw(&mut c);
        s.event(&Event::Key(Key::Enter));
        assert!(!s.over && s.score == 0 && s.best == 7);
        s.draw(&mut c);
    }
}
