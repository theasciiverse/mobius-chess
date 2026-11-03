mod ai;
mod app;
mod audio;
mod raster;
mod rng;
mod rules;
mod scene;
mod ui;

use ai::Strength;
use app::{App, Drag, MENU, Mode};
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, KeyboardEnhancementFlags, MouseButton, MouseEvent,
    MouseEventKind, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{supports_keyboard_enhancement, window_size};
use rules::Kind;
use std::io;
use std::time::{Duration, Instant, SystemTime};

const SNAPSHOT_EVERY: Duration = Duration::from_millis(500);

const HELP: &str = "mobius-chess [--black | --two | --watch] [--easy | --hard] [--seed N]

Möbius Chess: chess on a Möbius strip, in 3D in the terminal. The board's
left and right edges are joined with a half twist: off the h-file you come
back on the a-file upside down, so a1 is beside h8. Rooks run on round the
loop, bishops turn at the join, a pawn that takes across it walks back the
other way. No castling.

Click a piece and then where it goes, on the strip or the flat board, or
move the cursor with the arrows and press Enter. u takes back a move, Esc
opens the menu, ? shows help, m turns the sound off or on, q quits. Drag
the strip to turn it.

  --black    play Black (default: White, against the computer)
  --two      two players at one keyboard
  --watch    the computer against itself
  --easy, --hard   the computer's strength (default: normal)
  --seed N   fixed random seed
  --mute     start with the sound off
  --fps N    frames a second while the strip turns (default 30)

Logging: RUST_LOG=mobius_chess=debug mobius-chess 2>mobius-chess.log
";

fn main() -> io::Result<()> {
    env_logger::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    let after = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    if has("--help") || has("-h") {
        print!("{HELP}");
        return Ok(());
    }
    if has("--version") || has("-V") {
        println!("mobius-chess {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let seed = after("--seed")
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64));
    let mode = if has("--black") {
        Mode::Black
    } else if has("--two") {
        Mode::Two
    } else if has("--watch") {
        Mode::Watch
    } else {
        Mode::White
    };
    let strength = if has("--easy") {
        Strength::Easy
    } else if has("--hard") {
        Strength::Hard
    } else {
        Strength::Normal
    };
    // open audio before the alternate screen, so any ALSA chatter lands above it
    let audio = audio::Audio::new(has("--mute"));
    let mut app = App::new(mode, strength, seed, audio);
    let fps: f32 = after("--fps").and_then(|v| v.parse().ok()).unwrap_or(30.0f32).clamp(5.0, 60.0);
    app.frame = Duration::from_secs_f32(1.0 / fps);
    log::info!("start version {} mode {mode:?} strength {} seed {seed} audio {}", env!("CARGO_PKG_VERSION"), strength.name(), app.audio.available());

    let mut terminal = ratatui::init();
    let kitty = supports_keyboard_enhancement().unwrap_or(false);
    if kitty {
        let flags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES | KeyboardEnhancementFlags::REPORT_EVENT_TYPES;
        execute!(io::stdout(), PushKeyboardEnhancementFlags(flags))?;
    }
    execute!(io::stdout(), EnableMouseCapture)?;
    app.y_scale = cell_y_scale();
    let size = terminal.size()?;
    log::info!("terminal {}x{} kitty_keyboard {kitty} y_scale {:.3}", size.width, size.height, app.y_scale);
    let result = run(&mut terminal, &mut app);
    let _ = execute!(io::stdout(), DisableMouseCapture);
    if kitty {
        let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags);
    }
    ratatui::restore();
    result
}

/// How much wider than tall a half-block pixel is (see Ratty's Cube).
fn cell_y_scale() -> f32 {
    match window_size() {
        Ok(ws) if ws.columns > 0 && ws.rows > 0 && ws.width > 0 && ws.height > 0 => {
            let ratio = (ws.height as f32 / ws.rows as f32) / (ws.width as f32 / ws.columns as f32);
            if (1.5..=2.8).contains(&ratio) { 2.0 / ratio } else { 1.0 }
        }
        _ => 1.0,
    }
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> io::Result<()> {
    let mut last = Instant::now();
    let mut snapshot = Instant::now();
    loop {
        terminal.draw(|f| ui::draw(app, f.area(), f.buffer_mut()))?;
        if event::poll(app.idle_for())? {
            loop {
                match event::read()? {
                    Event::Key(k) => key(app, k),
                    Event::Mouse(m) => mouse(app, m),
                    Event::Resize(w, h) => {
                        app.y_scale = cell_y_scale();
                        log::info!("resize {w}x{h} y_scale {:.3}", app.y_scale);
                    }
                    _ => {}
                }
                if !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
        let now = Instant::now();
        app.step(now.duration_since(last).as_secs_f32().min(0.1));
        last = now;
        if app.quit {
            log::info!("quit");
            return Ok(());
        }
        if snapshot.elapsed() >= SNAPSHOT_EVERY {
            snapshot = Instant::now();
            log::debug!("snapshot {}", app.snapshot());
        }
    }
}

fn key(app: &mut App, k: KeyEvent) {
    log::debug!("key {:?} {:?} {:?}", k.code, k.kind, k.modifiers);
    if k.kind == KeyEventKind::Release {
        return;
    }
    app.touch();
    if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
        app.quit = true;
        return;
    }
    if app.help {
        app.help = false;
        return;
    }
    if let Some(sel) = app.menu {
        match k.code {
            KeyCode::Up => app.menu = Some((sel + MENU.len() - 1) % MENU.len()),
            KeyCode::Down => app.menu = Some((sel + 1) % MENU.len()),
            KeyCode::Esc => app.menu = None,
            KeyCode::Enter | KeyCode::Char(' ') => {
                log::info!("menu: {}", MENU[sel]);
                match sel {
                    0 => app.new_game(Mode::White),
                    1 => app.new_game(Mode::Black),
                    2 => app.new_game(Mode::Two),
                    3 => app.new_game(Mode::Watch),
                    4 => {
                        app.strength = app.strength.next();
                        return;
                    }
                    6 => app.quit = true,
                    _ => {}
                }
                app.menu = None;
            }
            KeyCode::Char('q') => app.quit = true,
            _ => {}
        }
        return;
    }
    if app.promoting.is_some() {
        let k = match k.code {
            KeyCode::Char('q' | 'Q') | KeyCode::Enter => Some(Kind::Queen),
            KeyCode::Char('r' | 'R') => Some(Kind::Rook),
            KeyCode::Char('b' | 'B') => Some(Kind::Bishop),
            KeyCode::Char('n' | 'N') => Some(Kind::Knight),
            KeyCode::Esc => {
                app.promoting = None;
                None
            }
            _ => None,
        };
        if let Some(k) = k {
            app.promote(k);
        }
        return;
    }
    match k.code {
        KeyCode::Char('q') => app.quit = true,
        KeyCode::Esc => {
            if app.selected.is_some() {
                app.selected = None;
            } else {
                app.menu = Some(0);
            }
        }
        KeyCode::Char('?') | KeyCode::F(1) => app.help = true,
        KeyCode::Char('u') | KeyCode::Backspace => app.undo(),
        KeyCode::Char('s') => app.spin = !app.spin,
        KeyCode::Char('m') => app.toggle_sound(),
        KeyCode::Char('0') | KeyCode::Home => app.cam = scene::Camera::HOME,
        KeyCode::Char('+' | '=') => app.cam.zoom = (app.cam.zoom * 1.1).min(3.0),
        KeyCode::Char('-' | '_') => app.cam.zoom = (app.cam.zoom / 1.1).max(0.5),
        KeyCode::Left => app.move_cursor(-1, 0),
        KeyCode::Right => app.move_cursor(1, 0),
        KeyCode::Up => app.move_cursor(0, 1),
        KeyCode::Down => app.move_cursor(0, -1),
        KeyCode::Enter | KeyCode::Char(' ') => {
            let c = app.cursor;
            app.choose(c);
        }
        _ => {}
    }
}

fn mouse(app: &mut App, m: MouseEvent) {
    log::debug!("mouse {:?} at {},{} {:?}", m.kind, m.column, m.row, m.modifiers);
    app.touch();
    if app.help || app.menu.is_some() {
        return;
    }
    let inside = |a: ratatui::layout::Rect| m.column >= a.x && m.column < a.x + a.width && m.row >= a.y && m.row < a.y + a.height;
    match m.kind {
        MouseEventKind::Down(MouseButton::Left) => {
            let b = app.board_area;
            if inside(b) {
                let (col, row) = (((m.column - b.x) / 3) as i8, (m.row - b.y) as i8);
                let (f, r) = if app.flipped() { (7 - col, row) } else { (col, 7 - row) };
                log::info!("click on the flat board at {}", rules::name(rules::square(f, r)));
                app.choose(rules::square(f, r));
                return;
            }
            let v = app.view_area;
            if inside(v) {
                let (px, py) = ((m.column - v.x) as usize, (m.row - v.y) as usize * 2 + 1);
                let pick = app.canvas.as_ref().map_or(0, |c| c.pick_at(px, py).max(c.pick_at(px, py - 1)));
                if pick > 0 {
                    log::info!("click on the strip at {}", rules::name(pick as usize - 1));
                    app.choose(pick as usize - 1);
                } else {
                    app.drag = Some(Drag::Orbit { last: (m.column, m.row) });
                }
            }
        }
        MouseEventKind::Drag(MouseButton::Left) => {
            if let Some(Drag::Orbit { last }) = app.drag {
                app.cam.yaw += (m.column as f32 - last.0 as f32) * 0.05;
                app.cam.pitch = (app.cam.pitch + (m.row as f32 - last.1 as f32) * 0.08).clamp(-1.4, 1.4);
                app.drag = Some(Drag::Orbit { last: (m.column, m.row) });
            }
        }
        MouseEventKind::Up(_) => app.drag = None,
        MouseEventKind::ScrollUp => app.cam.zoom = (app.cam.zoom * 1.08).min(3.0),
        MouseEventKind::ScrollDown => app.cam.zoom = (app.cam.zoom / 1.08).max(0.5),
        _ => {}
    }
}
