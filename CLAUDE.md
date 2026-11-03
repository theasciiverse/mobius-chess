# Möbius Chess

Chess on a Möbius strip, in 3D in the terminal, for the Asciiverse catalog.
Rust + Ratatui. Started 2026-11-03 (David: "could we make that happen?"),
after orhun's Ratty example `mobius_chess.rs`, a turning sculpture of the
board on a strip with no rules. The 3D view is to reuse Ratty's Cube's
renderer (copied, not shared, until a second game proves it).

## The board

An 8x8 board with its left and right edges joined by a half twist, as in
Tony Zeng's description (sites.math.washington.edu/~txz/pages/misc/chess_variants.html):
going left off the a-file comes back on the h-file upside down, so a1 is
beside h8, a2 beside h7. Files run round the loop, ranks across the strip,
the same layout as orhun's sculpture. Consequences, all in `src/rules.rs`
with tests from Zeng's examples:

- A line crossing the join comes out with up and down swapped: a bishop on
  c1 sees b2 a3, then h5 g4 f3 e2 d1, and changes square colour
- A rook along a rank goes round through the other side's rank: 7 squares
  on its file and 15 round the loop, 21 different squares (Zeng counts 22,
  the opposite square on its own file being on both lines)
- A pawn that captures across the join walks the other way afterwards and
  promotes on the edge it now heads for (a3xh5, then h4 ... h1)
- The strip has one edge: both back ranks lie end to end on it, and every
  "ring" (ranks k and 9-k) meets the opponent's at the join
- No corners

## The start position (decided by search, 2026-11-03, made calmer the same day)

The usual start does not work: a1 beside h8 means Rxh8 on move one, and
knights reach pawns across the join (4 captures for each side). Searching
all 5,040 back-rank arrangements showed no fair start exists with the
usual formation at all: whatever stands on a1 attacks something of
Black's across the join. The search (`setups4`) allows pawns a step up
(one pawn per file, on rank 2 or 3, pieces on rank 1 and on freed rank-2
squares) and requires that neither side can take, give check, or (with
CALM set) make a real threat with its first move (attack a piece worth
more than the attacker, or an undefended one), and every pawn is guarded:
2,888 starts, ranked by symmetry and naturalness, the best tried in the
engine (`start_trials`, Normal self-play). Chosen (David asked for a
calmer start than the one before):

```
3  . . P . . P . .
2  P P R P P R P P
1  . B N Q K N B .
```

The usual back rank without its rooks; they stand in the pawn line on c2
and f2, behind the c- and f-pawns, and come out once those move. The
corners, on the join, stay empty. Black mirrored (queen facing queen).
Engine: White's best four moves deep +0; in twelve Normal self-play games
the first big loss of material came at half-move 16 on average (the
start before: about 5), no mate before half-move 32, White 3 wins, Black
2, one draw, six still going at 60.

History: first `NBRQKRBN` (b- and g-pawns up) allowed Ng7# on move one;
then `BNRQKRNB` (a- and h-pawns up) was fair but sharp, 1. Nh7 hitting a
rook across the join, games over in 17 to 31 half-moves.

No castling. A pawn that has not moved may step two, including the c- and
f-pawns from rank 3.

Searches: `CALM=1 cargo test --release setup_search_4 -- --ignored --nocapture`,
`TRIAL_NORMAL=1 cargo test --release start_trials -- --ignored --nocapture`
(TRIAL_ONLY, TRIAL_SEED, TRIAL_GAMES to narrow it).

## Other versions (checked 2026-11-03)

A few browser versions exist, all 2026, all tiny: Artur73737's Möbius
Strip Chess (TypeScript, Three.js, a bot; no licence) twists the other
axis: ranks loop (past rank 8 back to rank 1, files mirrored), the a- and
h-files are hard edges, Black's pawns stand on rank 8 behind Black's
pieces, right across the seam from White's back rank; its "balanced"
setup swaps knights and rooks. A different game from Zeng's and ours,
where the armies face each other as usual and the loop runs sideways.
Shuvam-Banerji-Seal's Abyssal Fold (HTML, no licence) not looked into.
Others under the name are different games (noweh's lemniscate board,
VeldtCocktail's "phasing" pieces, a Möbius janggi). No terminal version.

## Licence

MIT (David, 2026-11-03: "MIT style!").

## Status (0.3.0, 2026-11-03): playable, with sound and a calm start

| File | What |
|---|---|
| `src/rules.rs` | the board and its join, moves, check, mate, promotion, en passant, draws (stalemate, fifty moves, threefold, bare kings), notation, the start; the start-position searches (ignored tests) |
| `src/ai.rs` | alpha-beta with iterative deepening and a capture search; values: material (bishop 340, it changes colour), pieces nearer the middle ranks (the loop has no middle files), pawns by progress toward the edge they now head for; Easy (depth 2, noise), Normal (depth 4, 1.2 s), Hard (depth 8, 3.5 s); `start_trials`, `ai_report` |
| `src/raster.rs` | Ratty's Cube's rasteriser, copied whole |
| `src/scene.rs` | the strip ((R + w cos t/2) cos t, w sin t/2, (R + w cos t/2) sin t), 4 slices per square, drawn two-sided; pieces turned on a lathe (7 sides), a box head for knights, on both faces of the band (a square is both sides of the paper) |
| `src/app.rs` | modes (play White, play Black, two players, watch), the computer in a thread, selection, promotion choice, take back, cursor, auto-spin after 4 s idle |
| `src/ui.rs` | the strip from 90x24 with the panel beside it, else the panel alone: the flat board (3 columns a square, the side playing at the bottom) with what lies across the join at each rank's ends, whose turn, the moves, menu, help |

- The squares on the strip are about 3.8 times longer round the loop than
  across (an 8x8 band as wide as it is long cannot be made without folding
  into itself); the flat board is the exact picture.
- Checked 2026-11-03 in castrec at 110x32 and 160x45: watch mode plays,
  e2-e4 by cursor and Enter, a click on the strip picks its square, take
  back, menu, help. 14 tests.

## Release

- Tags `vX.Y.Z`; `.github/workflows/release.yml` copied from Ratty's
  Cube's (glibc Linux needing libasound2, macOS, Windows).
- Preview `asciiverse/mobius-chess.cast` by `asciiverse/record-preview.sh`:
  watch mode, seed 2, 40 s at 5 frames a second (`--fps`; the turning
  strip repaints the whole view, 15 fps made 21 MB, this is 6.9 MB): from
  the calm start (0.3.0) a full game, the black king hunted up the board,
  16. Rf5#; still at 38 s, the mate. Copy it to `hub/site/casts/` after re-recording.
- Sound (0.2.0): a click for a move, a thud for a capture, a tone for
  check, fanfares for mate, a draw; `m` and `--mute`.

## Next

- Show the last move's path across the join on both boards
- Hints of legal moves when a piece is picked up are there; consider move
  animation along the strip

## Plan for the game (as started)

- Rules: done (moves across the join, check, mate, promotion, en
  passant, stalemate, fifty moves, threefold repetition, bare kings)
- A computer player (alpha-beta, material and mobility)
- The 3D view: the board as the strip (orhun's parametrisation), pieces as
  simple solids with distinct silhouettes, drawn by Ratty's Cube's
  rasteriser; orbit, auto-turn when idle; click a square on it
- Beside it, the flat board with the join marked (letters for pieces), a
  cursor, legal targets highlighted, the move list
- Modes: against the computer, two at one keyboard, watch
- Session logging
