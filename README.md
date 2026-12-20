<p align="center"><a href="https://asciiverse.sh"><img src="https://asciiverse.sh/img/logo.png" alt="Asciiverse: where text comes alive" width="396"></a></p>

> Part of [Asciiverse](https://asciiverse.sh), a free collection of over 400 terminal games and programs, old and new, installed and launched by one small client, [av](https://asciiverse.sh/get-av.html). To play this one: `av install mobius-chess`

# Möbius Chess

Chess on a Möbius strip, in 3D in your terminal.

The board's left and right edges are joined with a half twist: off the
h-file you come back on the a-file upside down, so a1 is beside h8. Rooks
run on round the loop, bishops turn at the join and change colour, a pawn
that takes across it walks back the other way and promotes on its own
first rank. The strip has one edge, and both back ranks lie on it end to
end, so the usual start would let the rooks take each other on move one;
this game starts from a position found by searching every arrangement
for one where neither side can take, give check or make a threat on the
first move.

```
3  . . P . . P . .
2  P P R P P R P P
1  . B N Q K N B .
```

## Playing

- Click a piece and then where it goes, on the strip or on the flat board,
  or move the cursor with the arrows and press Enter
- **u**: take back; **m**: sound; **Esc**: menu (play White or Black, two players, watch,
  the computer's strength); **?**: help; **q**: quit
- Drag the strip to turn it; **s**: spin on or off; **+ -**: zoom

```bash
cargo run --release              # you play White
cargo run --release -- --watch   # the computer against itself
```

## Credits

After Orhun Parmaksız's Möbius chess sculpture in Ratty
(https://github.com/orhun/ratty), and Tony Zeng's description of Möbius
chess. MIT.
