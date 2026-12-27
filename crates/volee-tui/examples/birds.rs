//! The birds screen with invented agents: `cargo run -p volee-tui --example birds`.
//!
//! Options: `--crowd` (30 agents), `--missions N`, `--long-names N`, `--shape NAME`,
//! `--say` (long messages), `--half` (half blocks), `--plumage pompon|nightingale|swallow`,
//! `--at N` (one still frame, N ticks in, for the window or `--size 80x24`), `--sheet FILE` (every
//! state at every size, as a PPM image), `--film N` (N frames, a form feed after each), `--time N`
//! (what N frames cost).
#![allow(clippy::print_stdout, clippy::too_many_lines)]

use std::fmt::Write as _;
use std::io::{self, Write as _};
use std::time::{Duration, Instant};

use ratatui::crossterm::{cursor, event, execute, terminal};
use volee_tui::birds::{Cell, Fineness, Painter, Plumage, Scene, TICKS, demo};

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |name: &str| args.iter().any(|a| a == name);
    let value = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    };
    let fine = if has("--half") {
        Fineness::Half
    } else {
        Fineness::Octant
    };
    let plumage = Plumage::ALL
        .into_iter()
        .find(|p| Some(p.name()) == value("--plumage"))
        .unwrap_or_default();
    if let Some(path) = value("--sheet") {
        let (w, h, px) = demo::sheet(plumage, fine);
        let mut out = format!("P6 {w} {h} 255\n").into_bytes();
        out.extend(px.iter().flat_map(|c| c.to_be_bytes().into_iter().skip(1)));
        return std::fs::write(path, out);
    }
    let size = value("--size")
        .and_then(|s| s.split_once('x'))
        .and_then(|(w, h)| Some((w.parse::<u16>().ok()?, h.parse::<u16>().ok()?)));
    let (cols, rows) = match size {
        Some(s) => s,
        None => terminal::size()?,
    };
    let mut flock = if has("--crowd") {
        demo::crowd()
    } else if let Some(n) = value("--missions").and_then(|n| n.parse().ok()) {
        demo::missions(n)
    } else if let Some(n) = value("--long-names").and_then(|n| n.parse().ok()) {
        demo::long_names(n)
    } else if let Some((_, flock)) =
        value("--shape").and_then(|name| demo::shapes().into_iter().find(|(n, _)| *n == name))
    {
        flock
    } else {
        demo::small_flock()
    };
    let Some(mut scene) = Scene::new(cols, rows, flock.clone()) else {
        println!("The window is too small: 80x24 at least.");
        return Ok(());
    };
    if has("--say") {
        demo::long_messages(&mut scene, &flock);
    }
    let mut painter = Painter::new(plumage, fine);
    if let Some(at) = value("--at").and_then(|n| n.parse::<u32>().ok()) {
        for t in 0..at {
            demo::story(&mut scene, &mut flock, t % demo::STORY);
            scene.tick();
        }
        let mut before = Vec::new();
        let text = changes(
            &mut before,
            &painter.frame(&scene, &demo::line(&scene)),
            cols,
        );
        println!("\x1b[2J{text}\x1b[0m\x1b[{rows};1H");
        return Ok(());
    }
    if let Some(n) = value("--film").and_then(|n| n.parse::<u32>().ok()) {
        let mut before = Vec::new();
        for t in 0..n {
            demo::story(&mut scene, &mut flock, t % demo::STORY);
            scene.tick();
            print!(
                "{}\x0c",
                changes(
                    &mut before,
                    &painter.frame(&scene, &demo::line(&scene)),
                    cols
                )
            );
        }
        return Ok(());
    }
    if let Some(n) = value("--time").and_then(|n| n.parse::<u32>().ok()) {
        let (mut before, mut bytes) = (Vec::new(), 0);
        changes(
            &mut before,
            &painter.frame(&scene, &demo::line(&scene)),
            cols,
        );
        let start = Instant::now();
        for t in 0..n {
            demo::story(&mut scene, &mut flock, t % demo::STORY);
            scene.tick();
            bytes += changes(
                &mut before,
                &painter.frame(&scene, &demo::line(&scene)),
                cols,
            )
            .len();
        }
        let each = start.elapsed().as_secs_f64() * 1000. / f64::from(n);
        println!("{each:.2} ms and {} bytes a frame", bytes / n as usize);
        return Ok(());
    }
    let mut out = io::stdout();
    terminal::enable_raw_mode()?;
    execute!(out, terminal::EnterAlternateScreen, cursor::Hide)?;
    let done = play(&mut scene, &mut painter, &mut flock, cols);
    execute!(out, cursor::Show, terminal::LeaveAlternateScreen)?;
    terminal::disable_raw_mode()?;
    done
}

/// Until `q`; `p` changes the plumage.
fn play(
    scene: &mut Scene,
    painter: &mut Painter,
    flock: &mut volee_tui::birds::Flock,
    mut cols: u16,
) -> io::Result<()> {
    let (mut before, mut plumage) = (Vec::new(), Plumage::default());
    for t in 0u32.. {
        let next = Instant::now() + Duration::from_millis(1000 / u64::from(TICKS));
        demo::story(scene, flock, t % demo::STORY);
        scene.tick();
        let text = changes(&mut before, &painter.frame(scene, &demo::line(scene)), cols);
        let mut out = io::stdout();
        write!(out, "\x1b[?2026h{text}\x1b[0m\x1b[?2026l")?;
        out.flush()?;
        while event::poll(next.saturating_duration_since(Instant::now()))? {
            match event::read()? {
                event::Event::Key(k) if k.code == event::KeyCode::Char('q') => return Ok(()),
                event::Event::Key(k) if k.code == event::KeyCode::Char('p') => {
                    plumage = plumage.next();
                    painter.set_plumage(plumage);
                }
                event::Event::Resize(w, h) if scene.resize(w, h) => {
                    cols = w;
                    before.clear();
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// What a terminal must receive to go from one frame to the next.
fn changes(before: &mut Vec<Cell>, now: &[Cell], cols: u16) -> String {
    let mut out = String::new();
    let (mut fg, mut bg, mut last) = (None, None, usize::MAX - 1);
    for (i, c) in now.iter().enumerate() {
        if before.get(i) == Some(c) {
            continue;
        }
        let cols = usize::from(cols);
        if last + 1 != i || i % cols == 0 {
            let _ = write!(out, "\x1b[{};{}H", i / cols + 1, i % cols + 1);
        }
        last = i;
        if c.ch != ' ' && fg != Some(c.fg) {
            fg = Some(c.fg);
            let _ = write!(
                out,
                "\x1b[38;2;{};{};{}m",
                c.fg >> 16,
                c.fg >> 8 & 255,
                c.fg & 255
            );
        }
        if bg != Some(c.bg) {
            bg = Some(c.bg);
            let _ = write!(
                out,
                "\x1b[48;2;{};{};{}m",
                c.bg >> 16,
                c.bg >> 8 & 255,
                c.bg & 255
            );
        }
        // The second half of a wide character is already there.
        if c.ch != '\0' {
            out.push(c.ch);
        }
    }
    before.clear();
    before.extend_from_slice(now);
    out
}
