//! The game: the board, whose turn, who plays which side, the computer
//! thinking in the background, the selection and cursor, the camera.

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use crate::ai::{self, Strength};
use crate::audio::{Audio, Sound};
use crate::raster::Canvas;
use crate::rng::Rng;
use crate::rules::{Board, Colour, Kind, Move, Status, file, rank};
use crate::scene::{Camera, Mark, Scene};
use ratatui::layout::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// you play White against the computer
    White,
    /// you play Black
    Black,
    /// two people at one keyboard
    Two,
    /// the computer against itself
    Watch,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::White => "You play White",
            Mode::Black => "You play Black",
            Mode::Two => "Two players",
            Mode::Watch => "Watch",
        }
    }
    pub fn human(self, c: Colour) -> bool {
        match self {
            Mode::White => c == Colour::White,
            Mode::Black => c == Colour::Black,
            Mode::Two => true,
            Mode::Watch => false,
        }
    }
}

pub struct Played {
    pub before: Board,
    pub m: Move,
    pub text: String,
}

pub enum Drag {
    Orbit { last: (u16, u16) },
}

pub struct App {
    pub board: Board,
    pub played: Vec<Played>,
    pub mode: Mode,
    pub strength: Strength,
    pub status: Status,
    pub selected: Option<usize>,
    pub cursor: usize,
    /// a pawn move waiting for its promotion piece
    pub promoting: Option<Move>,
    thinking: Option<Receiver<Option<Move>>>,
    pub thinking_since: Option<Instant>,
    rng: Rng,
    pub cam: Camera,
    pub spin: bool,
    last_touch: Instant,
    pub drag: Option<Drag>,
    pub canvas: Option<Canvas>,
    pub view_area: Rect,
    pub board_area: Rect,
    pub y_scale: f32,
    pub menu: Option<usize>,
    pub help: bool,
    pub quit: bool,
    pub note: Option<(String, Instant)>,
    pub audio: Audio,
    /// the shortest pause between frames while something moves
    pub frame: Duration,
}

pub const MENU: [&str; 7] = ["Play White", "Play Black", "Two players", "Watch", "Strength", "Back to the game", "Quit"];

impl App {
    pub fn new(mode: Mode, strength: Strength, seed: u64, audio: Audio) -> App {
        App {
            board: Board::start(),
            played: Vec::new(),
            mode,
            strength,
            status: Status::Playing,
            selected: None,
            cursor: crate::rules::square(4, 1),
            promoting: None,
            thinking: None,
            thinking_since: None,
            rng: Rng::new(seed),
            cam: Camera::HOME,
            spin: true,
            last_touch: Instant::now(),
            drag: None,
            canvas: None,
            view_area: Rect::default(),
            board_area: Rect::default(),
            y_scale: 1.0,
            menu: None,
            help: false,
            quit: false,
            note: None,
            audio,
            frame: Duration::from_millis(33),
        }
    }

    pub fn toggle_sound(&mut self) {
        self.audio.muted = !self.audio.muted;
        log::info!("sound {}", if self.audio.muted { "off" } else { "on" });
        self.audio.play(Sound::Toggle);
    }

    pub fn say(&mut self, s: &str) {
        log::info!("note: {s}");
        self.note = Some((s.to_string(), Instant::now()));
    }

    pub fn touch(&mut self) {
        self.last_touch = Instant::now();
    }

    pub fn new_game(&mut self, mode: Mode) {
        log::info!("new game: {} ({})", mode.name(), self.strength.name());
        self.board = Board::start();
        self.played.clear();
        self.mode = mode;
        self.status = Status::Playing;
        self.selected = None;
        self.promoting = None;
        self.thinking = None;
        self.thinking_since = None;
        self.cursor = crate::rules::square(4, if mode == Mode::Black { 6 } else { 1 });
    }

    pub fn your_turn(&self) -> bool {
        !self.status.over() && self.mode.human(self.board.turn) && self.thinking.is_none()
    }

    /// Board flipped so the side playing is at the bottom.
    pub fn flipped(&self) -> bool {
        self.mode == Mode::Black
    }

    fn keys(&self) -> Vec<u64> {
        self.played.iter().map(|p| p.before.key()).collect()
    }

    pub fn play(&mut self, m: Move) {
        let text = self.board.notation(m);
        log::info!("{:?} plays {text}", self.board.turn);
        let before = self.board.clone();
        let capture = self.board.at(m.to).is_some() || m.takes.is_some();
        self.board.apply(m);
        self.played.push(Played { before, m, text });
        self.selected = None;
        self.promoting = None;
        self.status = self.board.status(&self.keys());
        let sound = match self.status {
            Status::Mate(winner) => Sound::Mate(self.mode.human(winner) || self.mode == Mode::Watch),
            Status::Playing if self.board.in_check(self.board.turn) => Sound::Check,
            Status::Playing if capture => Sound::Capture,
            Status::Playing => Sound::Move,
            _ => Sound::Draw,
        };
        self.audio.play(sound);
        if self.status.over() {
            log::info!("game over: {}", self.status.describe());
        }
    }

    /// Takes back your last move (and the computer's reply).
    pub fn undo(&mut self) {
        if self.thinking.is_some() {
            return;
        }
        let mut n = 0;
        while let Some(p) = self.played.pop() {
            self.board = p.before;
            n += 1;
            if self.mode.human(self.board.turn) {
                break;
            }
        }
        if n > 0 {
            log::info!("took back {n} moves");
            self.status = Status::Playing;
            self.selected = None;
            self.promoting = None;
        }
    }

    /// A click or Enter on a square: pick up one of your pieces, or move the
    /// one picked up there.
    pub fn choose(&mut self, sq: usize) {
        if !self.your_turn() || self.promoting.is_some() {
            return;
        }
        self.cursor = sq;
        let mine = self.board.at(sq).is_some_and(|p| p.colour == self.board.turn);
        if let Some(from) = self.selected {
            let moves: Vec<Move> = self.board.legal_moves().into_iter().filter(|m| m.from == from && m.to == sq).collect();
            if let Some(&m) = moves.first() {
                if m.promote.is_some() {
                    log::info!("promotion: choose a piece");
                    self.promoting = Some(m);
                } else {
                    self.play(m);
                }
                return;
            }
            if mine && sq != from {
                self.selected = Some(sq);
            } else {
                self.selected = None;
            }
            return;
        }
        if mine {
            if self.board.legal_moves().iter().any(|m| m.from == sq) {
                self.selected = Some(sq);
                self.audio.play(Sound::Pick);
            } else {
                self.say("That piece has no move");
            }
        }
    }

    pub fn promote(&mut self, k: Kind) {
        if let Some(m) = self.promoting {
            self.play(Move { promote: Some(k), ..m });
        }
    }

    pub fn targets(&self) -> Vec<usize> {
        match self.selected {
            Some(from) => self.board.legal_moves().iter().filter(|m| m.from == from).map(|m| m.to).collect(),
            None => Vec::new(),
        }
    }

    pub fn marks(&self) -> [Mark; 64] {
        let mut marks = [Mark::None; 64];
        if let Some(p) = self.played.last() {
            marks[p.m.from] = Mark::LastMove;
            marks[p.m.to] = Mark::LastMove;
        }
        if self.board.in_check(self.board.turn)
            && let Some(k) = self.board.king(self.board.turn)
        {
            marks[k] = Mark::Check;
        }
        if self.your_turn() {
            marks[self.cursor] = Mark::Cursor;
        }
        for t in self.targets() {
            marks[t] = Mark::Target;
        }
        if let Some(s) = self.selected {
            marks[s] = Mark::Selected;
        }
        marks
    }

    pub fn scene(&self) -> Scene {
        let (w, h) = self.canvas.as_ref().map_or((1, 1), |c| (c.w, c.h));
        Scene::new(&self.cam, w, h, self.y_scale)
    }

    pub fn move_cursor(&mut self, df: i8, dr: i8) {
        let (df, dr) = if self.flipped() { (-df, -dr) } else { (df, dr) };
        let f = (file(self.cursor) + df).rem_euclid(8);
        let r = (rank(self.cursor) + dr).clamp(0, 7);
        self.cursor = crate::rules::square(f, r);
    }

    pub fn step(&mut self, dt: f32) {
        if self.note.as_ref().is_some_and(|(_, at)| at.elapsed() > Duration::from_secs(3)) {
            self.note = None;
        }
        if self.spin && self.drag.is_none() && self.last_touch.elapsed() > Duration::from_secs(4) {
            self.cam.yaw += dt * 0.12;
        }
        // the computer's turn: think in the background
        if !self.status.over() && !self.mode.human(self.board.turn) && self.menu.is_none() {
            match &self.thinking {
                None => {
                    let (tx, rx) = channel();
                    let b = self.board.clone();
                    let strength = self.strength;
                    let mut rng = Rng::new(self.rng.next());
                    std::thread::spawn(move || {
                        let _ = tx.send(ai::choose(&b, strength, &mut rng));
                    });
                    self.thinking = Some(rx);
                    self.thinking_since = Some(Instant::now());
                }
                Some(rx) => {
                    // in watch mode, give each move a moment on screen
                    let pause = if self.mode == Mode::Watch { Duration::from_millis(700) } else { Duration::from_millis(250) };
                    if self.thinking_since.is_some_and(|t| t.elapsed() < pause) {
                        return;
                    }
                    if let Ok(m) = rx.try_recv() {
                        self.thinking = None;
                        self.thinking_since = None;
                        if let Some(m) = m {
                            self.play(m);
                        }
                    }
                }
            }
        }
    }

    pub fn idle_for(&self) -> Duration {
        if self.thinking.is_some() || self.spin || self.drag.is_some() { self.frame } else { Duration::from_millis(250) }
    }

    pub fn snapshot(&self) -> String {
        format!(
            "turn {:?} mode {:?} strength {} status {:?} moves {} selected {:?} cursor {} thinking {} yaw {:.2} pitch {:.2}",
            self.board.turn,
            self.mode,
            self.strength.name(),
            self.status,
            self.played.len(),
            self.selected.map(crate::rules::name),
            crate::rules::name(self.cursor),
            self.thinking.is_some(),
            self.cam.yaw,
            self.cam.pitch
        )
    }
}
