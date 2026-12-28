use super::*;
use volee_live::Colours;

use crate::theme::Background;

fn installed(delta: bool) -> Installed {
    Installed {
        delta,
        syntaxes: ["Catppuccin Mocha", "Catppuccin Latte", "Nord"]
            .map(str::to_owned)
            .to_vec(),
        ..Installed::default()
    }
}

fn look(theme: &str, terminal: Appearance) -> Look {
    Look {
        theme: theme.to_owned(),
        terminal,
        ..Look::default()
    }
}

/// How well `text` is read on `ground`, as WCAG says: 4.5 is enough for a text.
fn contrast(text: (u8, u8, u8), ground: (u8, u8, u8)) -> f32 {
    let light = |(r, g, b): (u8, u8, u8)| {
        let one = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * one(r) + 0.7152 * one(g) + 0.0722 * one(b)
    };
    let (a, b) = (light(text), light(ground));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn bytes(hex: &str) -> (u8, u8, u8) {
    let at = |i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
    (at(1), at(3), at(5))
}

/// The second color of `option`, a ground.
fn ground_of(command: &str, option: &str) -> (u8, u8, u8) {
    let after = command.split(&format!("{option}='")).nth(1).unwrap();
    bytes(after.split('\'').next().unwrap().split(' ').nth(1).unwrap())
}

#[test]
fn delta_gets_the_ground_and_the_colors_of_every_theme() {
    for theme in crate::theme::all(&[]) {
        for terminal in [Appearance::Dark, Appearance::Light] {
            let look = look(&theme.id, terminal);
            let shades = Shades::of(&look, &installed(true));
            let command = shades.delta.unwrap();
            let palette = look.palette();
            let (yes, no) = match palette.appearance {
                Appearance::Dark => (" --dark ", " --light "),
                Appearance::Light => (" --light ", " --dark "),
            };
            assert!(command.contains(yes) && !command.contains(no), "{command}");
            assert!(shades.themed && shades.git.is_empty());
            let Color::Rgb(r, g, b) = palette.text else {
                panic!("{:?}", palette.text)
            };
            for option in [
                "--minus-style",
                "--minus-emph-style",
                "--plus-style",
                "--plus-emph-style",
            ] {
                let read = contrast((r, g, b), ground_of(&command, option));
                assert!(read >= 3.0, "{} {option}: {read}", theme.id);
            }
        }
    }
}

#[test]
fn the_lines_are_mixed_with_the_ground_they_are_drawn_on() {
    let mut look = look("classic", Appearance::Dark);
    let of = |look: &Look| {
        let command = Shades::of(look, &installed(true)).delta.unwrap();
        ground_of(&command, "--plus-style")
    };
    let near = of(&look);
    look.told = Some(Colours {
        text: (0xff, 0xff, 0xff),
        ground: (0, 0, 0),
    });
    let black = of(&look);
    assert!(black.0 < near.0 && black.2 < near.2, "{black:?} {near:?}");
    // The theme's own ground, once it is the one painted.
    look.background = Background::Theme;
    assert_eq!(of(&look), near);
}

#[test]
fn a_color_the_person_chose_keeps_volee_away_from_all_of_them() {
    for name in [
        "delta.syntax-theme",
        "delta.light",
        "delta.features",
        "delta.minus-style",
        "delta.hunk-header-decoration-style",
    ] {
        assert!(chooses_delta(name), "{name}");
    }
    for name in [
        "delta.navigate",
        "delta.side-by-side",
        "delta.line-numbers",
        "color.diff.old",
    ] {
        assert!(!chooses_delta(name), "{name}");
    }
    let look = look("classic", Appearance::Dark);
    let theirs = Installed {
        own_colors: true,
        ..installed(true)
    };
    let shades = Shades::of(&look, &theirs);
    assert_eq!(shades.delta.as_deref(), Some("delta --paging=always"));
    assert!(!shades.themed);
    let theirs = Installed {
        own_colors: true,
        ..installed(false)
    };
    let shades = Shades::of(&look, &theirs);
    assert!(shades.git.is_empty() && !shades.themed);
}

#[test]
fn git_alone_gets_the_colors_of_the_theme_too() {
    let shades = Shades::of(&look("classic", Appearance::Dark), &installed(false));
    assert_eq!(shades.delta, None);
    assert!(shades.git.contains(&"color.diff.old=#f38ba8".to_owned()));
    assert!(shades.git.contains(&"color.diff.new=#a6e3a1".to_owned()));
}

#[test]
fn a_syntax_theme_delta_does_not_have_is_not_asked_for() {
    let nord = look("nord", Appearance::Dark);
    let of = |installed: &Installed| Shades::of(&nord, installed).delta.unwrap();
    assert!(of(&installed(true)).contains("--syntax-theme='Nord'"));
    let older = Installed {
        syntaxes: vec!["GitHub".to_owned()],
        ..installed(true)
    };
    assert!(!of(&older).contains("--syntax-theme"));
    assert_eq!(syntax("dark\tNord").as_deref(), Some("Nord"));
}

#[test]
fn what_the_person_set_is_read_from_the_repository_too() {
    let dir = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        let mut git = Command::new("git");
        assert!(
            git.arg("-C")
                .arg(dir.path())
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    };
    git(&["init", "-q"]);
    git(&["config", "color.diff.old", "red"]);
    git(&["config", "delta.syntax-theme", "GitHub"]);
    // With delta on this machine or without it, one of the two counts.
    assert!(super::installed(dir.path()).own_colors);
    assert!(chosen("color.diff.old", false) && !chosen("color.diff.old", true));
    assert!(chosen("delta.light", true) && !chosen("delta.light", false));
}

#[test]
fn what_is_not_committed_is_asked_of_git() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(uncommitted(&dir.path().join("gone")), Uncommitted::Unknown);
    let mut init = Command::new("git");
    init.arg("init").arg("-q").arg(dir.path());
    assert!(init.status().unwrap().success());
    assert_eq!(uncommitted(dir.path()), Uncommitted::Nothing);
    std::fs::write(dir.path().join("new"), "a file git does not know").unwrap();
    assert_eq!(uncommitted(dir.path()), Uncommitted::Something);
}

#[test]
fn a_command_that_does_not_end_is_not_waited_for() {
    let mut sleep = Command::new("sleep");
    sleep.arg("30");
    let began = std::time::Instant::now();
    assert_eq!(said(sleep), None);
    assert!(began.elapsed() < Duration::from_secs(10));
}
