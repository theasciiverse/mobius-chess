# Möbius chess (working name)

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

## The start position (decided by search, 2026-11-03)

The usual start does not work: a1 beside h8 means Rxh8 on move one, and
knights reach pawns across the join (4 captures for each side). Searching
all 5,040 back-rank arrangements showed no fair start exists with the
usual formation at all: whatever stands on a1 attacks something of
Black's across the join. Allowing pawns a step up (one pawn per file, on
rank 2 or 3, pieces on rank 1 and on freed rank-2 squares) and requiring
that neither side can take anything or give check on move one and every
pawn is guarded left 4,582 starts, ranked by symmetry and naturalness;
the best were tried in the engine (`start_trials`: White's best four
moves deep, and self-play). Chosen, White's best worth +0:

```
3  P . . . . . . P
2  . P P P P P P .
1  B N R Q K R N B
```

Black mirrored (queen facing queen). Bishops in the corners, on the join.
The first choice (`NBRQKRBN`, b- and g-pawns up, close to Zeng's words
for his fix) failed in the engine: Ng7# on move one, a knight jumping
across the join into the square Black's g-pawn had left; the search then
gained the no-checks rule. No castling (rooks are not in the corners). A
pawn that has not moved may step two, including the a- and h-pawns from
rank 3.

Searches: `cargo test --release setup_search_4 -- --ignored --nocapture`,
`cargo test --release start_trials -- --ignored --nocapture`.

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

## Plan for the game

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
