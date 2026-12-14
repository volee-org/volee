//! Parse a real Claude Code screen (Rex `format=vt`) with candidate emulators:
//! time per frame (parse, then read every cell back) and what each one kept.
//! Usage: emubench <frame.vt> <cols> <rows> [<reference-text>]

use std::time::Instant;

/// What one cell shows, in a form every emulator can be reduced to.
#[derive(Clone, PartialEq, Debug)]
struct C {
    s: String,
    fg: Col,
    bg: Col,
    flags: u8, // bold 1, italic 2, inverse 4, underline 8, dim 16
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Col {
    Default,
    Idx(u8),
    Rgb(u8, u8, u8),
}

type Grid = (Vec<Vec<C>>, (u16, u16));

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).expect("frame");
    let cols: u16 = args[2].parse().expect("cols");
    let rows: u16 = args[3].parse().expect("rows");
    let reference = args.get(4).map(|p| std::fs::read_to_string(p).expect("reference"));
    println!("frame {} bytes, {cols}x{rows}", data.len());

    let mut grids: Vec<(&str, Grid)> = Vec::new();
    grids.push(("vt100", bench("vt100 0.18", || vt100_frame(&data, cols, rows))));
    grids.push(("alacritty", bench("alacritty_terminal 0.26", || alacritty_frame(&data, cols, rows))));
    #[cfg(feature = "ghostty")]
    grids.push(("ghostty", bench("libghostty-vt 0.2.2", || ghostty_frame(&data, cols, rows))));

    if let Some(reference) = reference {
        let want: Vec<&str> = reference.lines().collect();
        for (name, (grid, cursor)) in &grids {
            let wrong: Vec<usize> = (0..rows as usize)
                .filter(|&y| {
                    let got: String = grid[y].iter().map(|c| c.s.as_str()).collect();
                    got.trim_end() != want.get(y).map_or("", |l| l.trim_end())
                })
                .collect();
            println!("{name}: rows whose text differs from Rex's own text: {wrong:?}, cursor (col,row) {cursor:?}");
        }
    }
    let styled = grids[0].1.0.iter().flatten().filter(|c| c.fg != Col::Default || c.bg != Col::Default).count();
    println!("cells with a colour (vt100): {styled}");
    for i in 0..grids.len() {
        for j in i + 1..grids.len() {
            let (a, (ga, ca)) = &grids[i];
            let (b, (gb, cb)) = &grids[j];
            let mut diff = Vec::new();
            for (y, (ra, rb)) in ga.iter().zip(gb).enumerate() {
                for (x, (x1, x2)) in ra.iter().zip(rb).enumerate() {
                    if x1 != x2 {
                        diff.push((x, y, x1.clone(), x2.clone()));
                    }
                }
            }
            let text = diff.iter().filter(|d| d.2.s != d.3.s).count();
            let blank = diff.iter().filter(|d| d.2.s.is_empty() && d.3.s.is_empty()).count();
            let mut rows_hit: Vec<usize> = diff.iter().map(|d| d.1).collect();
            rows_hit.dedup();
            println!("{a} vs {b}: {} cells differ ({text} by character, {blank} only the colour under the second half of a wide character), rows {rows_hit:?}, cursor {ca:?} vs {cb:?}", diff.len());
            for d in diff.iter().take(6) {
                println!("    ({},{}) {:?} | {:?}", d.0, d.1, d.2, d.3);
            }
        }
    }
}

fn bench(name: &str, mut f: impl FnMut() -> Grid) -> Grid {
    let mut us = Vec::new();
    let mut last = None;
    for _ in 0..2000 {
        let t = Instant::now();
        last = Some(std::hint::black_box(f()));
        us.push(t.elapsed().as_secs_f64() * 1e6);
    }
    us.sort_by(f64::total_cmp);
    println!("{name:26} new+parse+read: p50 {:.0} us, p95 {:.0} us (n=2000)", us[1000], us[1900]);
    last.expect("ran")
}

/// `\r\n` is already in Rex's output; a last newline would scroll the screen.
fn trimmed(data: &[u8]) -> &[u8] {
    data.strip_suffix(b"\n").unwrap_or(data)
}

fn vt100_frame(data: &[u8], cols: u16, rows: u16) -> Grid {
    let mut p = vt100::Parser::new(rows.try_into().expect("rows"), cols.try_into().expect("cols"), 0);
    p.process(trimmed(data));
    let s = p.screen();
    let col = |c: vt100::Color| match c {
        vt100::Color::Default => Col::Default,
        vt100::Color::Idx(i) => Col::Idx(i),
        vt100::Color::Rgb(r, g, b) => Col::Rgb(r, g, b),
    };
    let grid = (0..rows)
        .map(|y| {
            (0..cols)
                .map(|x| {
                    let c = s.cell(y, x).expect("cell");
                    let sym = if c.is_wide_continuation() {
                        String::new()
                    } else if c.contents().is_empty() {
                        " ".into()
                    } else {
                        c.contents().to_string()
                    };
                    let flags = u8::from(c.bold())
                        | u8::from(c.italic()) << 1
                        | u8::from(c.inverse()) << 2
                        | u8::from(c.underline()) << 3
                        | u8::from(c.dim()) << 4;
                    C { s: sym, fg: col(c.fgcolor()), bg: col(c.bgcolor()), flags }
                })
                .collect()
        })
        .collect();
    let (row, column) = s.cursor_position();
    (grid, (column, row))
}

fn alacritty_frame(data: &[u8], cols: u16, rows: u16) -> Grid {
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::grid::Dimensions;
    use alacritty_terminal::index::{Column, Line};
    use alacritty_terminal::term::cell::Flags;
    use alacritty_terminal::term::{Config, Term};
    use alacritty_terminal::vte::ansi::{Color, NamedColor, Processor, StdSyncHandler};

    struct Size(usize, usize);
    impl Dimensions for Size {
        fn total_lines(&self) -> usize {
            self.1
        }
        fn screen_lines(&self) -> usize {
            self.1
        }
        fn columns(&self) -> usize {
            self.0
        }
    }
    let mut term = Term::new(Config::default(), &Size(cols as usize, rows as usize), VoidListener);
    let mut parser: Processor<StdSyncHandler> = Processor::new();
    parser.advance(&mut term, trimmed(data));
    let col = |c: Color| match c {
        Color::Named(NamedColor::Foreground | NamedColor::Background) => Col::Default,
        Color::Named(n) => Col::Idx(n as u16 as u8),
        Color::Indexed(i) => Col::Idx(i),
        Color::Spec(c) => Col::Rgb(c.r, c.g, c.b),
    };
    let grid = (0..rows as i32)
        .map(|y| {
            (0..cols as usize)
                .map(|x| {
                    let c = &term.grid()[Line(y)][Column(x)];
                    let sym = if c.flags.contains(Flags::WIDE_CHAR_SPACER) {
                        String::new()
                    } else {
                        let mut s = c.c.to_string();
                        s.extend(c.zerowidth().into_iter().flatten());
                        s
                    };
                    let flags = u8::from(c.flags.contains(Flags::BOLD))
                        | u8::from(c.flags.contains(Flags::ITALIC)) << 1
                        | u8::from(c.flags.contains(Flags::INVERSE)) << 2
                        | u8::from(c.flags.intersects(Flags::ALL_UNDERLINES)) << 3
                        | u8::from(c.flags.contains(Flags::DIM)) << 4;
                    C { s: sym, fg: col(c.fg), bg: col(c.bg), flags }
                })
                .collect()
        })
        .collect();
    let p = term.grid().cursor.point;
    (grid, (p.column.0 as u16, p.line.0 as u16))
}

#[cfg(feature = "ghostty")]
fn ghostty_frame(data: &[u8], cols: u16, rows: u16) -> Grid {
    use ratatui::style::{Color, Modifier};
    let mut screen = volee_term::Screen::new(cols, rows, 0).expect("screen");
    screen.feed(trimmed(data));
    let frame = screen.frame().expect("frame");
    let col = |c: Option<Color>| match c {
        None | Some(Color::Reset) => Col::Default,
        Some(Color::Indexed(i)) => Col::Idx(i),
        Some(Color::Rgb(r, g, b)) => Col::Rgb(r, g, b),
        Some(other) => panic!("unexpected colour {other:?}"),
    };
    let grid = frame
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|c| {
                    let m = c.style.add_modifier;
                    let flags = u8::from(m.contains(Modifier::BOLD))
                        | u8::from(m.contains(Modifier::ITALIC)) << 1
                        | u8::from(m.contains(Modifier::REVERSED)) << 2
                        | u8::from(m.contains(Modifier::UNDERLINED)) << 3
                        | u8::from(m.contains(Modifier::DIM)) << 4;
                    let s = if c.continuation {
                        String::new()
                    } else if c.symbol.is_empty() {
                        " ".into()
                    } else {
                        c.symbol.clone()
                    };
                    C { s, fg: col(c.style.fg), bg: col(c.style.bg), flags }
                })
                .collect()
        })
        .collect();
    (grid, screen.cursor_position())
}
