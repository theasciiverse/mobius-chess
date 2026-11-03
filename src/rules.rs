//! Chess on a Möbius strip.
//!
//! An 8x8 board whose left and right edges are joined with a half twist:
//! going left off the a-file comes back on the h-file upside down, so a1
//! sits next to h8 and a2 next to h7 (as in Tony Zeng's description of
//! Möbius chess). Everything else is ordinary chess. What the twist does:
//!
//! - a piece moving across the join comes out with "up" and "down"
//!   swapped, so a bishop changes direction there, and changes colour
//! - a rook along a rank goes all the way round, through the other side's
//!   rank, 15 squares, before it would meet itself (21 squares in all, the
//!   opposite square on its file being on both lines)
//! - a pawn that captures across the join walks the other way afterwards,
//!   and promotes on the edge it is now heading for
//! - the strip has one edge, not two: both back ranks lie on it, end to end
//!
//! Squares are numbered file + 8 * rank, file 0 (a) to 7 (h), rank 0 (1)
//! to 7 (8).

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Colour {
    White,
    Black,
}

impl Colour {
    pub fn other(self) -> Colour {
        match self {
            Colour::White => Colour::Black,
            Colour::Black => Colour::White,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl Kind {
    pub fn letter(self) -> char {
        match self {
            Kind::Pawn => 'P',
            Kind::Knight => 'N',
            Kind::Bishop => 'B',
            Kind::Rook => 'R',
            Kind::Queen => 'Q',
            Kind::King => 'K',
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Piece {
    pub kind: Kind,
    pub colour: Colour,
    /// a pawn's way forward, +1 up the ranks or -1 down; flips when the
    /// pawn crosses the join
    pub dir: i8,
    pub moved: bool,
}

pub fn file(sq: usize) -> i8 {
    (sq % 8) as i8
}
pub fn rank(sq: usize) -> i8 {
    (sq / 8) as i8
}
pub fn square(f: i8, r: i8) -> usize {
    (f + 8 * r) as usize
}
pub fn name(sq: usize) -> String {
    format!("{}{}", (b'a' + file(sq) as u8) as char, rank(sq) + 1)
}

/// One step of (df, dr) from `sq`: the square it lands on and whether it
/// crossed the join (and so turned upside down); None off the edge.
pub fn step(sq: usize, df: i8, dr: i8) -> Option<(usize, bool)> {
    let (f, r) = (file(sq) + df, rank(sq) + dr);
    if !(0..8).contains(&r) {
        return None;
    }
    if f < 0 {
        Some((square(f + 8, 7 - r), true))
    } else if f > 7 {
        Some((square(f - 8, 7 - r), true))
    } else {
        Some((square(f, r), false))
    }
}

/// The squares a slider reaches going (df, dr) from `sq`, in order, with
/// "up" swapped each time the line crosses the join; stops on the first
/// occupied square (included) or at the edge, and never comes back round
/// to `sq`.
pub fn ray(board: &Board, sq: usize, df: i8, dr: i8, mut visit: impl FnMut(usize) -> bool) {
    let (mut at, mut dr) = (sq, dr);
    for _ in 0..16 {
        let Some((next, crossed)) = step(at, df, dr) else { return };
        if next == sq {
            return;
        }
        if crossed {
            dr = -dr;
        }
        if !visit(next) || board.at(next).is_some() {
            return;
        }
        at = next;
    }
}

const KNIGHT: [(i8, i8); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
const KING: [(i8, i8); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
const ROOK: [(i8, i8); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
const BISHOP: [(i8, i8); 4] = [(1, 1), (-1, 1), (-1, -1), (1, -1)];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Move {
    pub from: usize,
    pub to: usize,
    /// a pawn reaching its far edge becomes this
    pub promote: Option<Kind>,
    /// en passant: the pawn taken is not on `to`
    pub takes: Option<usize>,
    /// castling: the rook's move too
    pub rook: Option<(usize, usize)>,
    /// the mover crossed the join (a pawn's way forward flips)
    pub crossed: bool,
}

impl Move {
    fn plain(from: usize, to: usize, crossed: bool) -> Move {
        Move { from, to, promote: None, takes: None, rook: None, crossed }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Playing,
    /// checkmate, won by this side
    Mate(Colour),
    Stalemate,
    FiftyMoves,
    Repetition,
    /// neither side has enough to mate
    Bare,
}

impl Status {
    pub fn over(self) -> bool {
        self != Status::Playing
    }

    pub fn describe(self) -> &'static str {
        match self {
            Status::Playing => "",
            Status::Mate(Colour::White) => "Checkmate: White wins",
            Status::Mate(Colour::Black) => "Checkmate: Black wins",
            Status::Stalemate => "Stalemate: a draw",
            Status::FiftyMoves => "Fifty moves without a capture or a pawn move: a draw",
            Status::Repetition => "The same position three times: a draw",
            Status::Bare => "Neither side can mate: a draw",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct Board {
    pub squares: [Option<Piece>; 64],
    pub turn: Colour,
    /// the square a pawn just skipped with its double step, and that pawn
    pub en_passant: Option<(usize, usize)>,
    /// half moves since a capture or a pawn move (the fifty-move rule)
    pub quiet: u32,
}

impl Board {
    pub fn empty() -> Board {
        Board { squares: [None; 64], turn: Colour::White, en_passant: None, quiet: 0 }
    }

    pub fn at(&self, sq: usize) -> Option<Piece> {
        self.squares[sq]
    }

    pub fn put(&mut self, sq: usize, kind: Kind, colour: Colour) {
        let dir = if colour == Colour::White { 1 } else { -1 };
        self.squares[sq] = Some(Piece { kind, colour, dir, moved: false });
    }

    /// A start position: White's back rank `back` (a to h) on rank 1 and its
    /// pawns on rank 2; Black the same, mirrored onto ranks 8 and 7 by
    /// `mirror` (a board symmetry: square to square).
    #[cfg(test)]
    pub fn setup(back: [Kind; 8], mirror: fn(usize) -> usize) -> Board {
        let mut b = Board::empty();
        for f in 0..8 {
            b.put(square(f, 0), back[f as usize], Colour::White);
            b.put(square(f, 1), Kind::Pawn, Colour::White);
            b.put(mirror(square(f, 0)), back[f as usize], Colour::Black);
            b.put(mirror(square(f, 1)), Kind::Pawn, Colour::Black);
        }
        b
    }

    /// The start position. The usual one does not work on the strip: both
    /// back ranks lie end to end on its one edge, so a1 stands beside h8 and
    /// the rook there takes at once, and knights reach pawns across the
    /// join. This one was found by searching every arrangement (setups4,
    /// with CALM set) for those where neither side can take, give check or
    /// make a real threat (attack a piece worth more than the attacker, or
    /// an undefended one) with its first move, and every pawn is guarded,
    /// then trying the most natural in the engine (src/ai.rs, start_trials:
    /// White's best four moves deep is worth nothing, and in twelve games
    /// at Normal the first big loss of material came at half-move 16 on
    /// average, against 5 for the start before):
    ///
    /// ```text
    /// 3  . . P . . P . .
    /// 2  P P R P P R P P
    /// 1  . B N Q K N B .
    /// ```
    ///
    /// the usual back rank without its rooks, which stand in the pawn line
    /// behind the c- and f-pawns and come out once those move; the corners,
    /// on the join, empty. Black mirrors it, queen facing queen. No castling.
    /// (Before: bishops in the corners, `BNRQKRNB` with the a- and h-pawns
    /// up, fair but sharp, 1. Nh7 hitting a rook; before that, knights in
    /// the corners, which allowed Ng7# on move one.)
    pub fn start() -> Board {
        use Kind::*;
        let mut b = Board::empty();
        let back = [None, Some(Bishop), Some(Knight), Some(Queen), Some(King), Some(Knight), Some(Bishop), None];
        for f in 0..8i8 {
            if let Some(k) = back[f as usize] {
                b.put(square(f, 0), k, Colour::White);
                b.put(square(f, 7), k, Colour::Black);
            }
            if f == 2 || f == 5 {
                b.put(square(f, 1), Rook, Colour::White);
                b.put(square(f, 6), Rook, Colour::Black);
            }
            let pawn_rank = if f == 2 || f == 5 { 2 } else { 1 };
            b.put(square(f, pawn_rank), Pawn, Colour::White);
            b.put(square(f, 7 - pawn_rank), Pawn, Colour::Black);
        }
        b
    }

    pub fn king(&self, c: Colour) -> Option<usize> {
        (0..64).find(|&s| self.at(s).is_some_and(|p| p.kind == Kind::King && p.colour == c))
    }

    /// Every square the piece on `sq` attacks (for a pawn, its two capture
    /// squares, whatever is on them).
    pub fn attacks(&self, sq: usize, mut visit: impl FnMut(usize)) {
        let Some(p) = self.at(sq) else { return };
        match p.kind {
            Kind::Pawn => {
                for df in [-1, 1] {
                    if let Some((t, _)) = step(sq, df, p.dir) {
                        visit(t);
                    }
                }
            }
            Kind::Knight => {
                for (df, dr) in KNIGHT {
                    if let Some((t, _)) = step(sq, df, dr) {
                        visit(t);
                    }
                }
            }
            Kind::King => {
                for (df, dr) in KING {
                    if let Some((t, _)) = step(sq, df, dr) {
                        visit(t);
                    }
                }
            }
            Kind::Bishop | Kind::Rook | Kind::Queen => {
                let dirs: &[(i8, i8)] = match p.kind {
                    Kind::Bishop => &BISHOP,
                    Kind::Rook => &ROOK,
                    _ => &KING,
                };
                for &(df, dr) in dirs {
                    ray(self, sq, df, dr, |t| {
                        visit(t);
                        true
                    });
                }
            }
        }
    }

    pub fn attacked(&self, sq: usize, by: Colour) -> bool {
        let mut hit = false;
        for s in 0..64 {
            if self.at(s).is_some_and(|p| p.colour == by) {
                self.attacks(s, |t| hit |= t == sq);
                if hit {
                    return true;
                }
            }
        }
        false
    }

    pub fn in_check(&self, c: Colour) -> bool {
        self.king(c).is_some_and(|k| self.attacked(k, c.other()))
    }

    fn pseudo(&self, out: &mut Vec<Move>) {
        let me = self.turn;
        for sq in 0..64 {
            let Some(p) = self.at(sq) else { continue };
            if p.colour != me {
                continue;
            }
            let mut add = |to: usize, crossed: bool| {
                if self.at(to).is_none_or(|q| q.colour != me) {
                    out.push(Move::plain(sq, to, crossed));
                }
            };
            match p.kind {
                Kind::Pawn => {
                    let last = |t: usize, dir: i8| (dir == 1 && rank(t) == 7) || (dir == -1 && rank(t) == 0);
                    let push = |m: Move, out: &mut Vec<Move>| {
                        let dir = if m.crossed { -p.dir } else { p.dir };
                        if last(m.to, dir) {
                            for k in [Kind::Queen, Kind::Rook, Kind::Bishop, Kind::Knight] {
                                out.push(Move { promote: Some(k), ..m });
                            }
                        } else {
                            out.push(m);
                        }
                    };
                    if let Some((one, _)) = step(sq, 0, p.dir)
                        && self.at(one).is_none()
                    {
                        push(Move::plain(sq, one, false), out);
                        if !p.moved
                            && let Some((two, _)) = step(one, 0, p.dir)
                            && self.at(two).is_none()
                        {
                            out.push(Move::plain(sq, two, false));
                        }
                    }
                    for df in [-1, 1] {
                        let Some((t, crossed)) = step(sq, df, p.dir) else { continue };
                        if self.at(t).is_some_and(|q| q.colour != me) {
                            push(Move::plain(sq, t, crossed), out);
                        } else if let Some((ep, victim)) = self.en_passant
                            && ep == t
                        {
                            out.push(Move { takes: Some(victim), ..Move::plain(sq, t, crossed) });
                        }
                    }
                }
                Kind::Knight | Kind::King => {
                    let jumps: &[(i8, i8)] = if p.kind == Kind::Knight { &KNIGHT } else { &KING };
                    for &(df, dr) in jumps {
                        if let Some((t, crossed)) = step(sq, df, dr) {
                            add(t, crossed);
                        }
                    }
                }
                _ => {
                    let dirs: &[(i8, i8)] = match p.kind {
                        Kind::Bishop => &BISHOP,
                        Kind::Rook => &ROOK,
                        _ => &KING,
                    };
                    for &(df, dr) in dirs {
                        // a slider's crossing only matters for pawns; record it anyway
                        let mut crossed = false;
                        let (mut at, mut ddr) = (sq, dr);
                        for _ in 0..16 {
                            let Some((next, c)) = step(at, df, ddr) else { break };
                            if next == sq {
                                break;
                            }
                            if c {
                                ddr = -ddr;
                                crossed = !crossed;
                            }
                            add(next, crossed);
                            if self.at(next).is_some() {
                                break;
                            }
                            at = next;
                        }
                    }
                }
            }
        }
        // castling, from the ordinary start squares only: king e1 or e8 with
        // an unmoved rook on its own back rank's a or h square
        if let Some(k) = self.king(me) {
            let home = if me == Colour::White { 0 } else { 7 };
            let kp = self.at(k).unwrap();
            if !kp.moved && k == square(4, home) && !self.in_check(me) {
                for (rook_file, between, king_to, rook_to) in [(7, &[5, 6][..], 6, 5), (0, &[1, 2, 3][..], 2, 3)] {
                    let rs = square(rook_file, home);
                    let ok_rook = self.at(rs).is_some_and(|r| r.kind == Kind::Rook && r.colour == me && !r.moved);
                    let clear = between.iter().all(|&f| self.at(square(f, home)).is_none());
                    let safe = [4, (4 + king_to) / 2, king_to].iter().all(|&f| !self.attacked(square(f, home), me.other()));
                    if ok_rook && clear && safe {
                        out.push(Move { rook: Some((rs, square(rook_to, home))), ..Move::plain(k, square(king_to, home), false) });
                    }
                }
            }
        }
    }

    pub fn apply(&mut self, m: Move) {
        let mut p = self.at(m.from).expect("a piece to move");
        let capture = self.at(m.to).is_some() || m.takes.is_some();
        self.quiet = if capture || p.kind == Kind::Pawn { 0 } else { self.quiet + 1 };
        if let Some(t) = m.takes {
            self.squares[t] = None;
        }
        self.en_passant = None;
        if p.kind == Kind::Pawn {
            if m.crossed {
                p.dir = -p.dir;
            }
            if (rank(m.to) - rank(m.from)).abs() == 2 && !m.crossed {
                self.en_passant = Some((square(file(m.from), (rank(m.from) + rank(m.to)) / 2), m.to));
            }
            if let Some(k) = m.promote {
                p.kind = k;
            }
        }
        p.moved = true;
        self.squares[m.from] = None;
        self.squares[m.to] = Some(p);
        if let Some((rf, rt)) = m.rook {
            let mut r = self.squares[rf].take().unwrap();
            r.moved = true;
            self.squares[rt] = Some(r);
        }
        self.turn = self.turn.other();
    }

    pub fn legal_moves(&self) -> Vec<Move> {
        let mut pseudo = Vec::with_capacity(64);
        self.pseudo(&mut pseudo);
        pseudo
            .into_iter()
            .filter(|&m| {
                let mut b = self.clone();
                b.apply(m);
                !b.in_check(self.turn)
            })
            .collect()
    }

    /// A number standing for the position (pieces, who is to move, en
    /// passant), for spotting repetitions.
    pub fn key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for s in &self.squares {
            s.map(|p| (p.kind, p.colour, p.dir)).hash(&mut h);
        }
        self.turn.hash(&mut h);
        self.en_passant.hash(&mut h);
        h.finish()
    }

    /// Neither side can mate: bare kings, or a king and one knight or
    /// bishop against a bare king.
    pub fn bare(&self) -> bool {
        let others: Vec<Kind> = self.squares.iter().flatten().filter(|p| p.kind != Kind::King).map(|p| p.kind).collect();
        others.is_empty() || (others.len() == 1 && matches!(others[0], Kind::Knight | Kind::Bishop))
    }

    /// How the game stands, given the keys of every earlier position.
    pub fn status(&self, earlier: &[u64]) -> Status {
        if self.legal_moves().is_empty() {
            return if self.in_check(self.turn) { Status::Mate(self.turn.other()) } else { Status::Stalemate };
        }
        if self.quiet >= 100 {
            return Status::FiftyMoves;
        }
        let k = self.key();
        if earlier.iter().filter(|&&e| e == k).count() >= 2 {
            return Status::Repetition;
        }
        if self.bare() {
            return Status::Bare;
        }
        Status::Playing
    }

    /// Short algebraic-style notation: Nf3, Bxh5, e4, exd5, O-O, e8=Q.
    pub fn notation(&self, m: Move) -> String {
        let p = self.at(m.from).unwrap();
        if m.rook.is_some() {
            return if file(m.to) == 6 { "O-O".into() } else { "O-O-O".into() };
        }
        let capture = self.at(m.to).is_some() || m.takes.is_some();
        let mut s = String::new();
        if p.kind == Kind::Pawn {
            if capture {
                s.push((b'a' + file(m.from) as u8) as char);
            }
        } else {
            s.push(p.kind.letter());
            // tell apart two of a kind that can both go there
            let others: Vec<usize> = self
                .legal_moves()
                .iter()
                .filter(|o| o.to == m.to && o.from != m.from && self.at(o.from).is_some_and(|q| q.kind == p.kind))
                .map(|o| o.from)
                .collect();
            if !others.is_empty() {
                if others.iter().all(|&o| file(o) != file(m.from)) {
                    s.push((b'a' + file(m.from) as u8) as char);
                } else if others.iter().all(|&o| rank(o) != rank(m.from)) {
                    s.push((b'1' + rank(m.from) as u8) as char);
                } else {
                    s.push_str(&name(m.from));
                }
            }
        }
        if capture {
            s.push('x');
        }
        s.push_str(&name(m.to));
        if let Some(k) = m.promote {
            s.push('=');
            s.push(k.letter());
        }
        let mut after = self.clone();
        after.apply(m);
        if after.in_check(after.turn) {
            s.push(if after.legal_moves().is_empty() { '#' } else { '+' });
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sq(n: &str) -> usize {
        let b = n.as_bytes();
        square((b[0] - b'a') as i8, (b[1] - b'1') as i8)
    }

    fn reach(b: &Board, from: &str) -> Vec<String> {
        let mut v = Vec::new();
        b.attacks(sq(from), |t| v.push(name(t)));
        v
    }

    #[test]
    fn a1_sits_next_to_h8() {
        assert_eq!(step(sq("a1"), -1, 0), Some((sq("h8"), true)));
        assert_eq!(step(sq("a2"), -1, 0), Some((sq("h7"), true)));
        assert_eq!(step(sq("h3"), 1, 0), Some((sq("a6"), true)));
    }

    #[test]
    fn a_bishop_turns_at_the_join() {
        // Zeng: a bishop on c1 sees b2 and a3, then h5, g4, f3, e2, d1
        let mut b = Board::empty();
        b.put(sq("c1"), Kind::Bishop, Colour::White);
        let mut up_left = Vec::new();
        ray(&b, sq("c1"), -1, 1, |t| {
            up_left.push(name(t));
            true
        });
        assert_eq!(up_left, ["b2", "a3", "h5", "g4", "f3", "e2", "d1"]);
    }

    #[test]
    fn a_rook_sees_twenty_one_squares() {
        // Zeng counts 22: 7 along the file and 15 round the loop. One square,
        // the opposite one on the rook's own file (d5 for d4), is on both
        // lines, so it is 21 different squares
        for start in ["a1", "d4", "h8", "e5"] {
            let mut b = Board::empty();
            b.put(sq(start), Kind::Rook, Colour::White);
            // left and right along the rank meet round the loop: count squares once
            let mut seen = reach(&b, start);
            seen.sort();
            seen.dedup();
            assert_eq!(seen.len(), 21, "{start}");
        }
    }

    #[test]
    fn a_pawn_captures_across_and_walks_back() {
        // Zeng: a white pawn on a3 takes on h5, then heads for h1
        let mut b = Board::empty();
        b.put(sq("e1"), Kind::King, Colour::White);
        b.put(sq("e8"), Kind::King, Colour::Black);
        b.put(sq("a3"), Kind::Pawn, Colour::White);
        b.put(sq("h5"), Kind::Knight, Colour::Black);
        let m = b.legal_moves().into_iter().find(|m| m.from == sq("a3") && m.to == sq("h5")).expect("axh5");
        b.apply(m);
        assert_eq!(b.at(sq("h5")).unwrap().dir, -1);
        b.turn = Colour::White;
        let next: Vec<String> = b.legal_moves().iter().filter(|m| m.from == sq("h5")).map(|m| name(m.to)).collect();
        assert_eq!(next, ["h4"]);
        // and it promotes on rank 1
        let mut b = Board::empty();
        b.put(sq("e1"), Kind::King, Colour::White);
        b.put(sq("e8"), Kind::King, Colour::Black);
        b.squares[sq("h2")] = Some(Piece { kind: Kind::Pawn, colour: Colour::White, dir: -1, moved: true });
        let promos = b.legal_moves().iter().filter(|m| m.from == sq("h2") && m.promote.is_some()).count();
        assert_eq!(promos, 4);
    }

    #[test]
    fn the_start_is_fair() {
        let b = Board::start();
        for c in [Colour::White, Colour::Black] {
            let mut x = b.clone();
            x.turn = c;
            let caps: Vec<String> = x.legal_moves().iter().filter(|m| x.at(m.to).is_some()).map(|&m| x.notation(m)).collect();
            assert!(caps.is_empty(), "{c:?} can take: {caps:?}");
            assert!(!x.in_check(c));
            let checks: Vec<String> = x
                .legal_moves()
                .iter()
                .filter(|&&m| {
                    let mut y = x.clone();
                    y.apply(m);
                    y.in_check(c.other())
                })
                .map(|&m| x.notation(m))
                .collect();
            assert!(checks.is_empty(), "{c:?} can check: {checks:?}");
        }
        for s in 0..64 {
            if let Some(p) = b.at(s)
                && p.kind == Kind::Pawn
            {
                let mut x = b.clone();
                x.squares[s] = None;
                x.put(s, Kind::Pawn, p.colour.other());
                assert!(x.attacked(s, p.colour), "the pawn on {} is guarded", name(s));
            }
        }
        // and no first move makes a real threat
        assert!(super::setups4::calm(&b));
        // a fair number of first moves
        assert!(b.legal_moves().len() >= 14, "{}", b.legal_moves().len());
    }

    #[test]
    fn mate_across_the_join() {
        // rank 1 runs on past h1 into rank 8 from the a side: a rook on c1
        // checks a king on a8, hemmed in by its own pawns; its one way out,
        // across the join to h2, is covered by the white king on g3
        let mut b = Board::empty();
        b.put(sq("a8"), Kind::King, Colour::Black);
        b.put(sq("a7"), Kind::Pawn, Colour::Black);
        b.put(sq("b7"), Kind::Pawn, Colour::Black);
        b.put(sq("b8"), Kind::Pawn, Colour::Black);
        b.put(sq("g3"), Kind::King, Colour::White);
        b.put(sq("c1"), Kind::Rook, Colour::White);
        b.turn = Colour::Black;
        assert!(b.in_check(Colour::Black));
        assert_eq!(b.status(&[]), Status::Mate(Colour::White));
        // without the king on g3, the black king walks across to h2
        b.squares[sq("g3")] = None;
        b.put(sq("e3"), Kind::King, Colour::White);
        let ways: Vec<String> = b.legal_moves().iter().map(|&m| b.notation(m)).collect();
        assert_eq!(ways, ["Kh2"]);
    }

    #[test]
    fn draws() {
        let mut b = Board::empty();
        b.put(sq("a1"), Kind::King, Colour::White);
        b.put(sq("d5"), Kind::King, Colour::Black);
        assert_eq!(b.status(&[]), Status::Bare);
        let k = b.key();
        assert_eq!(b.status(&[k, k]), Status::Repetition);
    }

    #[test]
    fn the_ordinary_start_does_not_work_here() {
        // the rook on a1 stands next to the rook on h8: Rxh8 at once
        use Kind::*;
        let b = Board::setup([Rook, Knight, Bishop, Queen, King, Bishop, Knight, Rook], |s| square(file(s), 7 - rank(s)));
        let caps: Vec<String> = b.legal_moves().iter().filter(|m| b.at(m.to).is_some()).map(|&m| b.notation(m)).collect();
        assert!(caps.contains(&"Rxh8".to_string()), "{caps:?}");
    }
}

#[cfg(test)]
mod setups {
    use super::*;
    use Kind::*;

    fn perms(items: &mut Vec<Kind>, k: usize, out: &mut Vec<[Kind; 8]>) {
        if k == items.len() {
            let a: [Kind; 8] = items.clone().try_into().unwrap();
            if !out.contains(&a) {
                out.push(a);
            }
            return;
        }
        for i in k..items.len() {
            items.swap(k, i);
            perms(items, k + 1, out);
            items.swap(k, i);
        }
    }

    pub fn mirror_ranks(s: usize) -> usize {
        square(file(s), 7 - rank(s))
    }
    pub fn mirror_point(s: usize) -> usize {
        square(7 - file(s), 7 - rank(s))
    }

    /// (captures White could make, captures Black could make, undefended pawns)
    pub fn faults(b: &Board) -> (usize, usize, usize) {
        let caps = |c: Colour| {
            let mut x = b.clone();
            x.turn = c;
            x.legal_moves().iter().filter(|m| x.at(m.to).is_some()).count()
        };
        let undefended = (0..64)
            .filter(|&s| b.at(s).is_some_and(|p| p.kind == Pawn))
            .filter(|&s| {
                let c = b.at(s).unwrap().colour;
                // defended: attacked by its own side, with the pawn imagined gone
                let mut x = b.clone();
                x.squares[s] = None;
                x.put(s, Pawn, c.other());
                !x.attacked(s, c)
            })
            .count();
        (caps(Colour::White), caps(Colour::Black), undefended)
    }

    /// cargo test --release setup_search -- --ignored --nocapture
    #[test]
    #[ignore]
    fn setup_search() {
        let standard = [Rook, Knight, Bishop, Queen, King, Bishop, Knight, Rook];
        let mut all = Vec::new();
        perms(&mut standard.to_vec(), 0, &mut all);
        println!("{} arrangements", all.len());
        for (mname, mirror) in [("ranks", mirror_ranks as fn(usize) -> usize), ("point", mirror_point)] {
            let mut good: Vec<(usize, [Kind; 8])> = Vec::new();
            for a in &all {
                let b = Board::setup(*a, mirror);
                if b.in_check(Colour::White) || b.in_check(Colour::Black) {
                    continue;
                }
                if faults(&b) == (0, 0, 0) {
                    let diff = a.iter().zip(&standard).filter(|(x, y)| x != y).count();
                    good.push((diff, *a));
                }
            }
            good.sort_by_key(|g| g.0);
            println!("mirror {mname}: {} fair starts", good.len());
            for (d, a) in good.iter().take(12) {
                let s: String = a.iter().map(|k| k.letter()).collect();
                println!("  {s}  ({d} squares from the usual)");
            }
        }
        let b = Board::setup(standard, mirror_ranks);
        println!("the usual start: {:?}", faults(&b));
    }
}

#[cfg(test)]
mod setups2 {
    use super::setups::{faults, mirror_point, mirror_ranks};
    use super::*;
    use Kind::*;

    /// White: pieces on b1..g1 and a2, h2 (in that order), pawns on b2..g2,
    /// a3, h3; Black by the mirror.
    pub fn template(slots: [Kind; 8], mirror: fn(usize) -> usize) -> Board {
        let mut b = Board::empty();
        let piece_sq = [square(1, 0), square(2, 0), square(3, 0), square(4, 0), square(5, 0), square(6, 0), square(0, 1), square(7, 1)];
        let pawn_sq = [square(1, 1), square(2, 1), square(3, 1), square(4, 1), square(5, 1), square(6, 1), square(0, 2), square(7, 2)];
        for i in 0..8 {
            b.put(piece_sq[i], slots[i], Colour::White);
            b.put(mirror(piece_sq[i]), slots[i], Colour::Black);
            b.put(pawn_sq[i], Pawn, Colour::White);
            b.put(mirror(pawn_sq[i]), Pawn, Colour::Black);
        }
        b
    }

    #[test]
    #[ignore]
    fn setup_search_2() {
        let mut all: Vec<[Kind; 8]> = Vec::new();
        fn perms(items: &mut Vec<Kind>, k: usize, out: &mut Vec<[Kind; 8]>) {
            if k == items.len() {
                let a: [Kind; 8] = items.clone().try_into().unwrap();
                if !out.contains(&a) {
                    out.push(a);
                }
                return;
            }
            for i in k..items.len() {
                items.swap(k, i);
                perms(items, k + 1, out);
                items.swap(k, i);
            }
        }
        perms(&mut vec![Rook, Knight, Bishop, Queen, King, Bishop, Knight, Rook], 0, &mut all);
        for (mname, mirror) in [("ranks", mirror_ranks as fn(usize) -> usize), ("point", mirror_point)] {
            let mut good = Vec::new();
            for a in &all {
                let b = template(*a, mirror);
                if b.in_check(Colour::White) || b.in_check(Colour::Black) {
                    continue;
                }
                if faults(&b) == (0, 0, 0) {
                    // closeness to the usual: the six middle pieces as N B Q K B N,
                    // the rooks out on a2 and h2
                    let want = [Knight, Bishop, Queen, King, Bishop, Knight, Rook, Rook];
                    let d = a.iter().zip(&want).filter(|(x, y)| x != y).count();
                    good.push((d, *a));
                }
            }
            good.sort_by_key(|g| g.0);
            println!("mirror {mname}: {} fair starts", good.len());
            for (d, a) in good.iter().take(10) {
                let s: String = a[..6].iter().map(|k| k.letter()).collect();
                println!("  b1-g1 {s}  a2 {}  h2 {}   ({d} from N B Q K B N / R R)", a[6].letter(), a[7].letter());
            }
        }
    }
}

#[cfg(test)]
mod setups3 {
    use super::setups::{faults, mirror_point, mirror_ranks};
    use super::setups2::template;
    use super::*;
    use Kind::*;

    #[test]
    #[ignore]
    fn setup_diagnose() {
        for (mname, mirror) in [("ranks", mirror_ranks as fn(usize) -> usize), ("point", mirror_point)] {
            for a in [[Knight, Bishop, Queen, King, Bishop, Knight, Rook, Rook], [Rook, Bishop, Queen, King, Bishop, Rook, Knight, Knight], [Bishop, Knight, Queen, King, Knight, Bishop, Rook, Rook]] {
                let b = template(a, mirror);
                let mut caps = Vec::new();
                for c in [Colour::White, Colour::Black] {
                    let mut x = b.clone();
                    x.turn = c;
                    for m in x.legal_moves() {
                        if x.at(m.to).is_some() {
                            caps.push(format!("{:?} {}", c, x.notation(m)));
                        }
                    }
                }
                let s: String = a.iter().map(|k| k.letter()).collect();
                println!("{mname} {s}: faults {:?} {:?}", faults(&b), caps);
            }
        }
    }
}

#[cfg(test)]
mod setups4 {
    use super::setups::{mirror_point, mirror_ranks};
    use super::*;
    use Kind::*;

    /// Squares attacked by each side, and each side's pieces and pawns.
    fn bits(b: &Board) -> ([u64; 2], [u64; 2], [u64; 2]) {
        let (mut att, mut occ, mut pawns) = ([0u64; 2], [0u64; 2], [0u64; 2]);
        for s in 0..64 {
            if let Some(p) = b.at(s) {
                let i = (p.colour == Colour::Black) as usize;
                occ[i] |= 1 << s;
                if p.kind == Pawn {
                    pawns[i] |= 1 << s;
                }
                b.attacks(s, |t| att[i] |= 1 << t);
            }
        }
        (att, occ, pawns)
    }

    /// Neither side can give check with its first move (so no mate in one:
    /// the first start found had Ng7#, a knight jumping across the join).
    pub fn no_checks(b: &Board) -> bool {
        [Colour::White, Colour::Black].iter().all(|&c| {
            let mut x = b.clone();
            x.turn = c;
            x.legal_moves().iter().all(|&m| {
                let mut y = x.clone();
                y.apply(m);
                !y.in_check(c.other())
            })
        })
    }

    /// No first move of either side makes a real threat: afterwards nothing
    /// of the mover's attacks an enemy piece worth more than the attacker,
    /// or one left undefended (the first fair start let 1. Nh7 hit a rook
    /// across the join).
    pub fn calm(b: &Board) -> bool {
        let worth = |k: Kind| match k {
            Pawn => 1,
            Knight | Bishop => 3,
            Rook => 5,
            Queen => 9,
            King => 100,
        };
        [Colour::White, Colour::Black].iter().all(|&c| {
            let mut x = b.clone();
            x.turn = c;
            x.legal_moves().iter().all(|&m| {
                let mut y = x.clone();
                y.apply(m);
                for s in 0..64 {
                    let Some(attacker) = y.at(s) else { continue };
                    if attacker.colour != c {
                        continue;
                    }
                    let mut bad = false;
                    y.attacks(s, |t| {
                        if let Some(v) = y.at(t)
                            && v.colour != c
                            && (worth(v.kind) > worth(attacker.kind) || !y.attacked(t, c.other()))
                        {
                            bad = true;
                        }
                    });
                    if bad {
                        return false;
                    }
                }
                true
            })
        })
    }

    pub fn fair(b: &Board) -> bool {
        let (att, occ, pawns) = bits(b);
        att[0] & occ[1] == 0 && att[1] & occ[0] == 0 && pawns[0] & !att[0] == 0 && pawns[1] & !att[1] == 0
    }

    fn perms(items: &mut Vec<Kind>, k: usize, out: &mut Vec<Vec<Kind>>) {
        if k == items.len() {
            if !out.contains(items) {
                out.push(items.clone());
            }
            return;
        }
        for i in k..items.len() {
            items.swap(k, i);
            perms(items, k + 1, out);
            items.swap(k, i);
        }
    }

    /// cargo test --release setup_search_4 -- --ignored --nocapture
    #[test]
    #[ignore]
    fn setup_search_4() {
        let mut arrangements = Vec::new();
        perms(&mut vec![Rook, Knight, Bishop, Queen, King, Bishop, Knight, Rook], 0, &mut arrangements);
        for (mname, mirror) in [("ranks", mirror_ranks as fn(usize) -> usize), ("point", mirror_point)] {
            let mut found = Vec::new();
            // pawns stepped up to rank 3 on the files in `up` (bit mask, at most 2)
            for up in 0u32..256 {
                if up.count_ones() > 2 {
                    continue;
                }
                let mut piece_squares: Vec<usize> = (0..8).map(|f| square(f, 0)).collect();
                for f in 0..8 {
                    if up & (1 << f) != 0 {
                        piece_squares.push(square(f, 1));
                    }
                }
                let n = piece_squares.len();
                // which squares stay empty
                for empty in 0u32..(1 << n) {
                    if empty.count_ones() as usize != n - 8 {
                        continue;
                    }
                    let used: Vec<usize> = (0..n).filter(|i| empty & (1 << i) == 0).map(|i| piece_squares[i]).collect();
                    for a in &arrangements {
                        let mut b = Board::empty();
                        for f in 0..8i8 {
                            let ps = if up & (1 << f) != 0 { square(f, 2) } else { square(f, 1) };
                            b.put(ps, Pawn, Colour::White);
                            b.put(mirror(ps), Pawn, Colour::Black);
                        }
                        for (k, &s) in a.iter().zip(&used) {
                            b.put(s, *k, Colour::White);
                            b.put(mirror(s), *k, Colour::Black);
                        }
                        if fair(&b) && no_checks(&b) && (std::env::var_os("CALM").is_none() || calm(&b)) {
                            found.push((up, used.clone(), a.clone()));
                        }
                    }
                }
            }
            println!("mirror {mname}: {} fair starts", found.len());
            // how natural: symmetric left to right, king and queen in the
            // middle, bishops on both colours, pawns stepped up symmetrically
            let score = |up: u32, used: &Vec<usize>, a: &Vec<Kind>| -> i32 {
                let flip = |s: usize| square(7 - file(s), rank(s));
                let mut sc = 0;
                if (0..8).all(|f| (up >> f & 1) == (up >> (7 - f) & 1)) {
                    sc += 3;
                }
                let at = |s: usize| used.iter().position(|&u| u == s).map(|i| a[i]);
                if used.iter().all(|&s| at(flip(s)).is_some()) {
                    sc += 3;
                }
                let kindsym = used.iter().all(|&s| {
                    let (x, y) = (at(s).unwrap(), at(flip(s)));
                    y == Some(x) || matches!((x, y), (Queen, Some(King)) | (King, Some(Queen)))
                });
                if kindsym {
                    sc += 3;
                }
                let k = used[a.iter().position(|&k| k == King).unwrap()];
                let q = used[a.iter().position(|&k| k == Queen).unwrap()];
                if rank(k) == 0 && (3..=4).contains(&file(k)) && rank(q) == 0 && (3..=4).contains(&file(q)) {
                    sc += 2;
                }
                let bs: Vec<usize> = used.iter().zip(a).filter(|(_, k)| **k == Bishop).map(|(s, _)| *s).collect();
                if (file(bs[0]) + rank(bs[0])) % 2 != (file(bs[1]) + rank(bs[1])) % 2 {
                    sc += 1;
                }
                sc
            };
            found.sort_by_key(|(up, used, a)| -score(*up, used, a));
            println!("  best score {}", score(found[0].0, &found[0].1, &found[0].2));
            for (up, used, a) in found.iter().take(12) {
                let mut rows = [['.'; 8]; 3];
                for (s, k) in used.iter().zip(a) {
                    rows[rank(*s) as usize][file(*s) as usize] = k.letter();
                }
                for f in 0..8 {
                    let r = if up & (1 << f) != 0 { 2 } else { 1 };
                    rows[r][f] = 'P';
                }
                println!("  score {}:  1 {}  2 {}  3 {}", score(*up, used, a), rows[0].iter().collect::<String>(), rows[1].iter().collect::<String>(), rows[2].iter().collect::<String>());
            }
        }
    }
}
