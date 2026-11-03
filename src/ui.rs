//! What is on screen: the strip in 3D, and beside it (or alone, in a small
//! terminal) the flat board with the join marked, whose turn it is and the
//! moves so far.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

use crate::app::{App, MENU, Mode};
use crate::raster::Canvas;
use crate::rules::{Colour, Status, name, square};
use crate::scene::square_rgb;

const AMBER: Color = Color::Rgb(255, 176, 0);
const GREEN: Color = Color::Rgb(80, 250, 123);
const DIM: Color = Color::Rgb(120, 130, 140);
const TEXT: Color = Color::Rgb(210, 214, 220);
const PANEL_BG: Color = Color::Rgb(10, 12, 14);
pub const PANEL_W: u16 = 38;

fn put(buf: &mut Buffer, x: u16, y: u16, s: &str, style: Style, max: u16) {
    let area = buf.area;
    if y >= area.y + area.height || x >= area.x + area.width {
        return;
    }
    let width = max.min(area.x + area.width - x) as usize;
    buf.set_stringn(x, y, s, width, style);
}

fn rgb(c: [f32; 3]) -> Color {
    Color::Rgb(c[0] as u8, c[1] as u8, c[2] as u8)
}

pub fn draw(app: &mut App, area: Rect, buf: &mut Buffer) {
    let with_view = area.width >= 90 && area.height >= 24;
    let panel = if with_view { Rect { x: area.x + area.width - PANEL_W, width: PANEL_W, ..area } } else { area };
    if with_view {
        let view = Rect { width: area.width - PANEL_W, ..area };
        app.view_area = view;
        let (w, h) = (view.width as usize, view.height as usize * 2);
        if app.canvas.as_ref().is_none_or(|c| c.w != w || c.h != h) {
            app.canvas = Some(Canvas::new(w.max(1), h.max(2)));
        }
        let scene = app.scene();
        let marks = app.marks();
        let board = app.board.clone();
        let canvas = app.canvas.as_mut().unwrap();
        scene.draw(canvas, &board, &marks);
        canvas.blit(buf, view);
        put(buf, view.x + 2, view.y + 1, "MÖBIUS CHESS", Style::default().fg(AMBER).add_modifier(Modifier::BOLD), view.width);
    } else {
        app.view_area = Rect::default();
    }
    side(app, panel, buf);
    if let Some(sel) = app.menu {
        menu(app, sel, area, buf);
    }
    if app.help {
        help(area, buf);
    }
}

fn side(app: &mut App, area: Rect, buf: &mut Buffer) {
    buf.set_style(area, Style::default().bg(PANEL_BG));
    let x0 = area.x + (area.width.saturating_sub(34)) / 2;
    let mut y = area.y + 1;
    put(buf, x0, y, "The ends meet with a twist: off", Style::default().fg(DIM), 34);
    put(buf, x0, y + 1, "one side, on at the other (h1|a8)", Style::default().fg(DIM), 34);
    y += 3;
    // the flat board, the side playing at the bottom
    let marks = app.marks();
    let flip = app.flipped();
    let sx = x0 + 6;
    app.board_area = Rect { x: sx, y, width: 24, height: 8 };
    for row in 0..8i8 {
        let r = if flip { row } else { 7 - row };
        let yy = y + row as u16;
        // what lies across the join from the two ends of this rank
        let (left_end, right_end) = if flip { (square(7, r), square(0, r)) } else { (square(0, r), square(7, r)) };
        let across = |s: usize, df: i8| crate::rules::step(s, df, 0).map(|(t, _)| name(t)).unwrap_or_default();
        let (l, rr) = if flip { (across(left_end, 1), across(right_end, -1)) } else { (across(left_end, -1), across(right_end, 1)) };
        put(buf, x0, yy, &format!("{l:>2}‹ {}", r + 1), Style::default().fg(DIM), 6);
        put(buf, sx + 24, yy, &format!(" ›{rr}"), Style::default().fg(DIM), 4);
        for col in 0..8i8 {
            let f = if flip { 7 - col } else { col };
            let s = square(f, r);
            let bg = rgb(square_rgb(s, marks[s]));
            let (txt, fg) = match app.board.at(s) {
                Some(p) => (
                    format!(" {} ", p.kind.letter()),
                    if p.colour == Colour::White { Color::Rgb(255, 255, 255) } else { Color::Rgb(16, 14, 18) },
                ),
                None => ("   ".into(), TEXT),
            };
            put(buf, sx + col as u16 * 3, yy, &txt, Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD), 3);
        }
    }
    let files: String = (0..8).map(|c| format!(" {} ", (b'a' + if flip { 7 - c } else { c } as u8) as char)).collect();
    put(buf, sx, y + 8, &files, Style::default().fg(DIM), 24);
    y += 10;

    // whose turn, and how it stands
    let (line, colour) = match app.status {
        Status::Playing => {
            let side = if app.board.turn == Colour::White { "White" } else { "Black" };
            let check = if app.board.in_check(app.board.turn) { ", in check!" } else { "" };
            if app.your_turn() {
                (format!("{side} to move{check}"), if check.is_empty() { GREEN } else { AMBER })
            } else {
                (format!("{side} is thinking{check}"), DIM)
            }
        }
        s => (s.describe().to_string(), AMBER),
    };
    put(buf, x0, y, &line, Style::default().fg(colour).add_modifier(Modifier::BOLD), 34);
    let who = match app.mode {
        Mode::Two | Mode::Watch => format!("{}", app.mode.name()),
        m => format!("{}, computer {}", m.name(), app.strength.name()),
    };
    put(buf, x0, y + 1, &who, Style::default().fg(DIM), 34);
    y += 3;
    if app.promoting.is_some() {
        put(buf, x0, y, "Promote to: Q R B N", Style::default().fg(AMBER).add_modifier(Modifier::BOLD), 34);
        y += 2;
    }
    if let Some((n, _)) = &app.note {
        put(buf, x0, y, n, Style::default().fg(AMBER), 34);
        y += 2;
    }

    // the moves so far, newest at the bottom
    let bottom = area.y + area.height - 3;
    let lines: Vec<String> = app
        .played
        .chunks(2)
        .enumerate()
        .map(|(i, pair)| format!("{:>3}. {:<9}{}", i + 1, pair[0].text, pair.get(1).map_or("", |p| p.text.as_str())))
        .collect();
    let room = bottom.saturating_sub(y) as usize;
    for l in lines.iter().skip(lines.len().saturating_sub(room)) {
        put(buf, x0, y, l, Style::default().fg(TEXT), 34);
        y += 1;
    }
    put(buf, x0, area.y + area.height - 2, "click or Enter: pick up, put down", Style::default().fg(DIM), 34);
    put(buf, x0, area.y + area.height - 1, "u undo  Esc menu  ? help", Style::default().fg(DIM), 34);
}

fn boxed(area: Rect, w: u16, h: u16, buf: &mut Buffer) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    let r = Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h };
    for y in r.y..r.y + r.height {
        for x in r.x..r.x + r.width {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.reset();
                cell.set_bg(PANEL_BG);
            }
        }
    }
    r
}

fn menu(app: &App, sel: usize, area: Rect, buf: &mut Buffer) {
    let r = boxed(area, 30, MENU.len() as u16 + 4, buf);
    put(buf, r.x + 2, r.y + 1, "MÖBIUS CHESS", Style::default().fg(AMBER).add_modifier(Modifier::BOLD).bg(PANEL_BG), r.width - 3);
    for (i, item) in MENU.iter().enumerate() {
        let text = if *item == "Strength" { format!("Strength: {}", app.strength.name()) } else { item.to_string() };
        let style = if i == sel { Style::default().fg(Color::Black).bg(AMBER) } else { Style::default().fg(TEXT).bg(PANEL_BG) };
        put(buf, r.x + 2, r.y + 3 + i as u16, &format!(" {text:<24}"), style, r.width - 3);
    }
}

fn help(area: Rect, buf: &mut Buffer) {
    let lines = [
        "MÖBIUS CHESS",
        "",
        "Chess on a Möbius strip: the board's left",
        "and right edges are joined with a half",
        "twist. Off the h-file you come back on the",
        "a-file, upside down: a1 is beside h8.",
        "",
        "Rooks and queens run on round the loop,",
        "bishops turn at the join and change colour,",
        "a pawn that takes across the join walks",
        "back the other way and promotes on its own",
        "first rank. No castling.",
        "",
        "Click a piece, then where it goes (on the",
        "strip or the flat board), or move the",
        "cursor with the arrows and press Enter.",
        "",
        "u  take back     Esc  menu   q  quit",
        "drag the strip to turn it; s  spin on/off",
        "m  sound on/off",
        "+ -  zoom        0  look home",
    ];
    let r = boxed(area, 48, lines.len() as u16 + 2, buf);
    for (i, l) in lines.iter().enumerate() {
        let style = if i == 0 { Style::default().fg(AMBER).add_modifier(Modifier::BOLD) } else { Style::default().fg(TEXT) };
        put(buf, r.x + 2, r.y + 1 + i as u16, l, style.bg(PANEL_BG), r.width - 3);
    }
}
