//! The shape of the tree, kept from one run to the next: one line for each thing, ids last.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::str::{FromStr, SplitWhitespace};

use super::gauge::Gauge;
use super::layout::{Cut, Layout, Leafy, Moon, OLDEST, Part, Perch, Row};

/// Changes with the lines below: a file from another version is not read.
const VERSION: &str = "oak-1";

fn quoted(s: &str) -> String {
    // Spaces would cut an id in two.
    serde_json::Value::from(s)
        .to_string()
        .replace(' ', "\\u0020")
}

fn flag(b: bool) -> u8 {
    u8::from(b)
}

/// The words of one line, read in order.
struct Words<'a>(SplitWhitespace<'a>);

impl Words<'_> {
    fn next<T: FromStr>(&mut self) -> Option<T> {
        self.0.next()?.parse().ok()
    }

    fn float(&mut self) -> Option<f64> {
        self.next().filter(|v: &f64| v.is_finite() && v.abs() < 1e4)
    }

    /// A length or a height, at most this long.
    fn within(&mut self, most: f64) -> Option<f64> {
        self.float().filter(|v| (0. ..=most).contains(v))
    }

    fn flag(&mut self) -> Option<bool> {
        self.next::<u8>().map(|v| v == 1)
    }

    fn side(&mut self) -> Option<i32> {
        self.next().filter(|s| matches!(s, -1 | 1))
    }

    fn id(&mut self) -> Option<String> {
        serde_json::from_str(self.0.next()?).ok()
    }
}

impl Layout {
    /// A compact text, to keep.
    pub(crate) fn write(&self) -> String {
        let mut s = String::new();
        // Writing to a string cannot fail.
        let _ = self.write_to(&mut s);
        s
    }

    fn write_to(&self, s: &mut String) -> std::fmt::Result {
        let (g, m) = (&self.gauge, self.moon);
        writeln!(
            s,
            "{VERSION} {} {} {} {} {} {} {} {}",
            self.w,
            self.h,
            g.u,
            flag(self.folded),
            g.leads,
            m.x,
            m.y,
            m.r
        )?;
        for p in &self.parts {
            let ribbon = p.ribbon.map_or(-1, i64::from);
            writeln!(
                s,
                "bough {} {} {} {} {} {} {} {} {ribbon} {}",
                p.side,
                p.yc,
                p.dc,
                p.fork,
                p.d1,
                p.ease,
                p.pace,
                flag(p.headed),
                quoted(&p.id)
            )?;
            for r in &p.rows {
                writeln!(s, "row {} {}", r.y, flag(r.central))?;
                for q in &r.perches {
                    let id = q.id.as_deref().map_or("null".to_owned(), quoted);
                    let (last, alone, added) = (flag(q.last), flag(q.alone), flag(q.added));
                    writeln!(s, "perch {} {} {last} {alone} {added} {id}", q.x, q.y)?;
                }
            }
        }
        for d in &self.leafy {
            let key = quoted(&d.key);
            writeln!(s, "leaves {} {} {} {} {key}", d.side, d.y, d.long, d.u)?;
        }
        for c in &self.cuts {
            writeln!(s, "cut {} {} {} {}", c.side, c.y, c.age, quoted(&c.of))?;
        }
        writeln!(s, "end")
    }

    /// Read it back. `None` when it is damaged or from another version: grow another one.
    pub(crate) fn read(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let mut head = Words(lines.next()?.strip_prefix(VERSION)?.split_whitespace());
        let (w, h): (i32, i32) = (head.next()?, head.next()?);
        if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
            return None;
        }
        let (wf, hf) = (f64::from(w), f64::from(h));
        let u = head.float().filter(|u| (0.3..=1.5).contains(u))?;
        let folded = head.flag()?;
        let leads = head.next::<u32>().filter(|n| (1..=999).contains(n))?;
        let moon = Moon {
            x: head.within(wf)?,
            y: head.within(hf)?,
            r: head.within(hf)?,
        };
        let mut l = Self {
            w,
            h,
            folded,
            moon,
            cuts: Vec::new(),
            gauge: Gauge::new(f64::from(w), u, folded, leads),
            parts: Vec::new(),
            leafy: Vec::new(),
        };
        let mut whole = false;
        for line in lines {
            let mut q = Words(line.split_whitespace());
            match q.0.next()? {
                "bough" => l.parts.push(Part {
                    side: q.side()?,
                    yc: q.float()?,
                    dc: q.float()?,
                    fork: q.float()?,
                    d1: q.float()?,
                    ease: q.float()?,
                    pace: q.float()?,
                    headed: q.flag()?,
                    ribbon: u32::try_from(q.next::<i64>()?).ok(),
                    id: q.id()?,
                    rows: Vec::new(),
                }),
                "row" => l.parts.last_mut()?.rows.push(Row {
                    y: q.float()?,
                    central: q.flag()?,
                    perches: Vec::new(),
                }),
                "perch" => {
                    let row = l.parts.last_mut()?.rows.last_mut()?;
                    row.perches.push(Perch {
                        x: q.float()?,
                        y: q.float()?,
                        last: q.flag()?,
                        alone: q.flag()?,
                        added: q.flag()?,
                        id: serde_json::from_str(q.0.next()?).ok()?,
                    });
                }
                "leaves" => l.leafy.push(Leafy {
                    side: q.side()?,
                    y: q.within(hf)?,
                    long: q.within(wf)?,
                    u: q.within(1.5)?,
                    key: q.id()?,
                }),
                "cut" => l.cuts.push(Cut {
                    side: q.side()?,
                    y: q.float()?,
                    age: q.next().filter(|a| *a < OLDEST)?,
                    of: q.id()?,
                }),
                "end" => whole = true,
                _ => return None,
            }
        }
        // A file cut short, or numbers that put somebody outside of the window.
        let rooted = l
            .parts
            .iter()
            .all(|p| p.rows.iter().filter(|r| r.central).count() == 1 && l.is_inside(p));
        // Nobody is in two places.
        let mut seen = HashSet::new();
        let once = l.parts.iter().all(|p| seen.insert(p.id.as_str())) && {
            let mut seen = HashSet::new();
            let mut perches = l.parts.iter().flat_map(Part::taken);
            perches.all(|q| seen.insert(q.id.as_deref()))
        };
        (whole && rooted && once).then_some(l)
    }
}
