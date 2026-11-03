//! The computer player: alpha-beta search, deepening until its time is up,
//! with a capture-only search at the leaves so it does not stop counting in
//! the middle of an exchange.
//!
//! What it values follows the strip: the loop has no middle files (every
//! file is like every other), so pieces are better nearer the middle ranks,
//! the ones furthest from the strip's one edge; pawns are better the nearer
//! they are to the edge they promote on, whichever way they are walking.

use crate::rng::Rng;
use crate::rules::{Board, Colour, Kind, Move, rank};
use std::time::{Duration, Instant};

const MATE: i32 = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    Easy,
    Normal,
    Hard,
}

impl Strength {
    pub fn name(self) -> &'static str {
        match self {
            Strength::Easy => "Easy",
            Strength::Normal => "Normal",
            Strength::Hard => "Hard",
        }
    }
    pub fn next(self) -> Strength {
        match self {
            Strength::Easy => Strength::Normal,
            Strength::Normal => Strength::Hard,
            Strength::Hard => Strength::Easy,
        }
    }
    /// (deepest search, time per move, random noise in centipawns)
    fn settings(self) -> (u32, Duration, i32) {
        match self {
            Strength::Easy => (2, Duration::from_millis(400), 90),
            Strength::Normal => (4, Duration::from_millis(1200), 15),
            Strength::Hard => (8, Duration::from_millis(3500), 0),
        }
    }
}

pub fn value(k: Kind) -> i32 {
    match k {
        Kind::Pawn => 100,
        // a bishop is worth a little more here: it changes colour at the join
        Kind::Knight => 300,
        Kind::Bishop => 340,
        Kind::Rook => 500,
        Kind::Queen => 920,
        Kind::King => 0,
    }
}

/// From the side to move's point of view.
fn eval(b: &Board) -> i32 {
    let mut score = 0;
    for s in 0..64 {
        let Some(p) = b.at(s) else { continue };
        let r = rank(s);
        let middle = (7 - (2 * r - 7).abs()) as i32; // 0 on the edge, 6 in the middle ranks
        let v = value(p.kind)
            + match p.kind {
                Kind::Pawn => {
                    let progress = if p.dir == 1 { r } else { 7 - r } as i32;
                    progress * progress * 3
                }
                Kind::Knight | Kind::Bishop => middle * 6,
                Kind::Queen => middle * 3,
                Kind::Rook => 0,
                // the king keeps to the edge while there is a queen about
                Kind::King => -middle * 4,
            };
        score += if p.colour == b.turn { v } else { -v };
    }
    score
}

fn order(b: &Board, moves: &mut [Move], best: Option<Move>) {
    let victim = |m: &Move| b.at(m.to).map_or(0, |p| value(p.kind)) + m.takes.map_or(0, |_| 100);
    moves.sort_by_key(|m| {
        let mut k = -(victim(m) * 10 - b.at(m.from).map_or(0, |p| value(p.kind)) / 10);
        if m.promote.is_some() {
            k -= 8000;
        }
        if Some(*m) == best {
            k -= 100_000;
        }
        k
    });
}

struct Search {
    deadline: Instant,
    nodes: u64,
    stopped: bool,
}

impl Search {
    fn out_of_time(&mut self) -> bool {
        self.nodes += 1;
        if self.nodes % 256 == 0 && Instant::now() > self.deadline {
            self.stopped = true;
        }
        self.stopped
    }

    fn quiesce(&mut self, b: &Board, mut alpha: i32, beta: i32, depth: u32) -> i32 {
        let stand = eval(b);
        if stand >= beta || depth == 0 || self.out_of_time() {
            return stand;
        }
        alpha = alpha.max(stand);
        let mut caps: Vec<Move> = b.legal_moves().into_iter().filter(|m| b.at(m.to).is_some() || m.takes.is_some() || m.promote == Some(Kind::Queen)).collect();
        order(b, &mut caps, None);
        for m in caps {
            let mut c = b.clone();
            c.apply(m);
            let s = -self.quiesce(&c, -beta, -alpha, depth - 1);
            if s >= beta {
                return s;
            }
            alpha = alpha.max(s);
        }
        alpha
    }

    fn negamax(&mut self, b: &Board, depth: u32, mut alpha: i32, beta: i32, ply: i32) -> i32 {
        if self.out_of_time() {
            return 0;
        }
        let mut moves = b.legal_moves();
        if moves.is_empty() {
            return if b.in_check(b.turn) { -MATE + ply } else { 0 };
        }
        if b.quiet >= 100 || b.bare() {
            return 0;
        }
        if depth == 0 {
            return self.quiesce(b, alpha, beta, 4);
        }
        order(b, &mut moves, None);
        let mut best = -MATE * 2;
        for m in moves {
            let mut c = b.clone();
            c.apply(m);
            let s = -self.negamax(&c, depth - 1, -beta, -alpha, ply + 1);
            best = best.max(s);
            alpha = alpha.max(s);
            if alpha >= beta {
                break;
            }
        }
        best
    }
}

/// The computer's move, None when it has none.
pub fn choose(b: &Board, strength: Strength, rng: &mut Rng) -> Option<Move> {
    let (max_depth, time, noise) = strength.settings();
    let start = Instant::now();
    let mut s = Search { deadline: start + time, nodes: 0, stopped: false };
    let mut moves = b.legal_moves();
    if moves.is_empty() {
        return None;
    }
    let mut best: Option<(Move, i32)> = None;
    for depth in 1..=max_depth {
        order(b, &mut moves, best.map(|(m, _)| m));
        let mut alpha = -MATE * 2;
        let mut this: Option<(Move, i32)> = None;
        for &m in &moves {
            let mut c = b.clone();
            c.apply(m);
            let jitter = if noise > 0 { (rng.next() % (2 * noise as u64 + 1)) as i32 - noise } else { 0 };
            let score = -s.negamax(&c, depth - 1, -MATE * 2, -alpha + noise, 1) + jitter;
            if s.stopped {
                break;
            }
            if this.is_none_or(|(_, v)| score > v) {
                this = Some((m, score));
                alpha = alpha.max(score);
            }
        }
        if s.stopped {
            // a depth cut short still tells us its best so far if it got one
            if let Some(t) = this
                && best.is_none_or(|(_, v)| t.1 > v)
            {
                best = Some(t);
            }
            break;
        }
        best = this;
        log::debug!("depth {depth}: {:?} after {} nodes, {:?}", best.map(|(m, v)| (b.notation(m), v)), s.nodes, start.elapsed());
        if best.is_some_and(|(_, v)| v.abs() > MATE - 100) {
            break;
        }
    }
    log::info!("computer ({}) chose {:?} after {} nodes in {:?}", strength.name(), best.map(|(m, v)| (b.notation(m), v)), s.nodes, start.elapsed());
    best.map(|(m, _)| m)
}

#[allow(dead_code)]
pub fn side_name(c: Colour) -> &'static str {
    match c {
        Colour::White => "White",
        Colour::Black => "Black",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{Board, Colour, Kind, square};

    fn sq(n: &str) -> usize {
        let b = n.as_bytes();
        square((b[0] - b'a') as i8, (b[1] - b'1') as i8)
    }

    #[test]
    fn finds_the_mate_across_the_join() {
        // White to move: Rc1 mates round the loop (the king on a8, its way
        // out to h2 covered by the king on g3)
        let mut b = Board::empty();
        b.put(sq("a8"), Kind::King, Colour::Black);
        b.put(sq("a7"), Kind::Pawn, Colour::Black);
        b.put(sq("b7"), Kind::Pawn, Colour::Black);
        b.put(sq("b8"), Kind::Pawn, Colour::Black);
        b.put(sq("g3"), Kind::King, Colour::White);
        b.put(sq("c3"), Kind::Rook, Colour::White);
        let m = choose(&b, Strength::Normal, &mut Rng::new(1)).unwrap();
        let mut after = b.clone();
        after.apply(m);
        assert!(after.legal_moves().is_empty() && after.in_check(Colour::Black), "chose {}", b.notation(m));
    }

    #[test]
    fn takes_a_free_queen() {
        let mut b = Board::empty();
        b.put(sq("e1"), Kind::King, Colour::White);
        b.put(sq("e8"), Kind::King, Colour::Black);
        b.put(sq("d4"), Kind::Knight, Colour::White);
        b.put(sq("c6"), Kind::Queen, Colour::Black);
        let m = choose(&b, Strength::Normal, &mut Rng::new(1)).unwrap();
        assert_eq!(b.notation(m), "Nxc6");
    }

    #[test]
    fn plays_a_whole_game_against_itself() {
        let mut b = Board::start();
        let mut rng = Rng::new(5);
        let mut seen = Vec::new();
        for _ in 0..60 {
            if b.status(&seen).over() {
                break;
            }
            let m = choose(&b, Strength::Easy, &mut rng).expect("a move");
            seen.push(b.key());
            b.apply(m);
        }
    }
}

#[cfg(test)]
mod report {
    use super::*;

    /// cargo test --release ai_report -- --ignored --nocapture
    #[test]
    #[ignore]
    fn ai_report() {
        for strength in [Strength::Easy, Strength::Normal, Strength::Hard] {
            let mut b = Board::start();
            let mut rng = Rng::new(9);
            let mut seen = Vec::new();
            let mut line = Vec::new();
            let t = Instant::now();
            let mut plies = 0;
            while plies < 30 && !b.status(&seen).over() {
                let m = choose(&b, strength, &mut rng).unwrap();
                line.push(b.notation(m));
                seen.push(b.key());
                b.apply(m);
                plies += 1;
            }
            println!("{}: {} plies in {:?} ({:?}/ply), {}", strength.name(), plies, t.elapsed(), t.elapsed() / plies.max(1), b.status(&seen).describe());
            println!("  {}", line.join(" "));
        }
    }
}

#[cfg(test)]
mod start_trials {
    use super::*;
    use crate::rules::{Kind, square};

    /// White from three rank strings (rank 1, 2, 3; '.' empty), Black mirrored.
    pub fn from_rows(rows: [&str; 3]) -> Board {
        let mut b = Board::empty();
        for (r, row) in rows.iter().enumerate() {
            for (f, ch) in row.chars().enumerate() {
                let k = match ch {
                    'P' => Kind::Pawn,
                    'N' => Kind::Knight,
                    'B' => Kind::Bishop,
                    'R' => Kind::Rook,
                    'Q' => Kind::Queen,
                    'K' => Kind::King,
                    _ => continue,
                };
                b.put(square(f as i8, r as i8), k, Colour::White);
                b.put(square(f as i8, 7 - r as i8), k, Colour::Black);
            }
        }
        b
    }

    fn material(b: &Board) -> i32 {
        (0..64).filter_map(|s| b.at(s)).map(|p| if p.colour == Colour::White { value(p.kind) } else { -value(p.kind) }).sum()
    }

    /// cargo test --release start_trials -- --ignored --nocapture
    #[test]
    #[ignore]
    fn start_trials() {
        let all = [
            ("now", ["BNRQKRNB", ".PPPPPP.", "P......P"]),
            ("C1", [".BNQKNB.", "PPRPPRPP", "..P..P.."]),
            ("C2", [".BNQKNB.", "PRPPPPRP", ".P....P."]),
            ("C3", [".BRQKRB.", "PNPPPPNP", ".P....P."]),
        ];
        let only = std::env::var("TRIAL_ONLY").unwrap_or_default();
        let candidates: Vec<_> = all.into_iter().filter(|(n, _)| only.is_empty() || only.split(',').any(|o| o == *n)).collect();
        let (first_seed, games): (u64, u64) = (std::env::var("TRIAL_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(0), std::env::var("TRIAL_GAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(4));
        let strength = if std::env::var_os("TRIAL_NORMAL").is_some() { Strength::Normal } else { Strength::Easy };
        for (name, rows) in candidates {
            let b = from_rows(rows);
            // a deep look from the start: how good is White's best?
            let (mut s, start) = (Search { deadline: Instant::now() + Duration::from_secs(6), nodes: 0, stopped: false }, Instant::now());
            let mut best = (-MATE * 2, String::new());
            for m in b.legal_moves() {
                let mut c = b.clone();
                c.apply(m);
                let v = -s.negamax(&c, 3, -MATE * 2, MATE * 2, 1);
                if v > best.0 {
                    best = (v, b.notation(m));
                }
            }
            // and four games at Normal against itself, 40 plies each
            let mut results = Vec::new();
            for seed in first_seed..first_seed + games {
                let mut g = b.clone();
                let mut rng = Rng::new(seed + 1);
                let mut seen = Vec::new();
                let mut plies = 0;
                let mut first_big_swing = None;
                while plies < 60 && !g.status(&seen).over() {
                    let m = choose(&g, strength, &mut rng).unwrap();
                    seen.push(g.key());
                    g.apply(m);
                    plies += 1;
                    if first_big_swing.is_none() && material(&g).abs() >= 300 {
                        first_big_swing = Some(plies);
                    }
                }
                results.push(format!("{} after {plies} plies, material {:+}, first swing {:?}", match g.status(&seen) {
                    crate::rules::Status::Playing => "playing",
                    s => s.describe(),
                }, material(&g), first_big_swing));
            }
            println!("{name} {:?}: White's best at depth 4 {} ({:+}) in {:?}", rows, best.1, best.0, start.elapsed());
            for r in results {
                println!("    {r}");
            }
        }
    }
}
