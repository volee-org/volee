//! The color an agent has of its own: the coat the daemon chose for it, once
//! (ADR 0062). It is on its name, on the link that goes to it and, fainter, on
//! its frame (ADR 0071, point 13).
//!
//! These two functions are the only place that decides it, for the cards and for
//! the list. An agent the daemon gave no coat has none here either: gray.

use ratatui::style::Color;
use volee_proto::ui::UiAgent;

use crate::theme::{self, Role};

/// How far from the red of the theme a coat has to be. Two colors 0.05 apart are
/// hard to tell at a glance (`volee_proto::plumage::gap`): red calls the person,
/// so nothing may be taken for it, not even from the corner of an eye.
const APART: f32 = 0.11;
/// How far from the green and the yellow of the states a coat has to be to go on a
/// frame. There, green says that there is work to read and yellow that an opinion
/// is asked for. In the palettes volee has, no coat is
/// between 0.097 and 0.110.
const TOLD: f32 = 0.10;
/// How far a faint coat goes toward the ground.
const PALE: f32 = 0.5;

/// The color of its name, and of the link that goes to it.
pub(crate) fn coat(agent: &UiAgent) -> Color {
    own(agent).unwrap_or_else(|| theme::DIM.into())
}

/// The color of its frame, when no state speaks there: gray also when it would be
/// the faint green or yellow of a state. Both are compared before they fade: a
/// faint color is far from every full one, gray included.
pub(crate) fn pale(agent: &UiAgent) -> Color {
    let told = |coat: &Color| {
        let mut states = [Role::Green, Role::Yellow].into_iter();
        states.any(|state| gap(*coat, state.into()) < TOLD)
    };
    let coat = own(agent).filter(|coat| !told(coat));
    coat.map_or_else(|| theme::FAINT.into(), faint)
}

/// The color of its frame on the lineage of the selected agent: the whole coat, or a
/// brighter gray where the faint one is gray.
pub(super) fn bright(agent: &UiAgent) -> Color {
    if pale(agent) == Color::from(theme::FAINT) {
        theme::DIM.into()
    } else {
        coat(agent)
    }
}

pub(super) fn faint(coat: Color) -> Color {
    theme::mix(coat, theme::BASE, PALE)
}

/// Its coat, unless the theme draws it, whole or faint, too close to its red.
fn own(agent: &UiAgent) -> Option<Color> {
    let coat = theme::hue(agent.plumage?.coat);
    let far = |color| gap(color, Role::Red.into()) >= APART;
    (far(coat) && far(faint(coat))).then_some(coat)
}

/// How far two colors are for the eye: the distance between them in `OKLab`.
fn gap(one: Color, other: Color) -> f32 {
    let Some((a, b)) = oklab(one).zip(oklab(other)) else {
        // One of the sixteen of the terminal: nobody knows what it looks like.
        return if one == other { 0.0 } else { f32::INFINITY };
    };
    let square = |at: usize| (a[at] - b[at]).powi(2);
    (square(0) + square(1) + square(2)).sqrt()
}

/// A color in `OKLab` (Björn Ottosson, 2020).
fn oklab(color: Color) -> Option<[f32; 3]> {
    let Color::Rgb(red, green, blue) = color else {
        return None;
    };
    let [red, green, blue] = [red, green, blue].map(|byte| {
        let part = f32::from(byte) / 255.0;
        if part <= 0.040_45 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    });
    let long = (0.412_221_5 * red + 0.536_332_5 * green + 0.051_446 * blue).cbrt();
    let middle = (0.211_903_5 * red + 0.680_699_5 * green + 0.107_397 * blue).cbrt();
    let short = (0.088_302_5 * red + 0.281_718_8 * green + 0.629_978_7 * blue).cbrt();
    Some([
        0.210_454_3 * long + 0.793_617_8 * middle - 0.004_072_1 * short,
        1.977_998_5 * long - 2.428_592_2 * middle + 0.450_593_7 * short,
        0.025_904 * long + 0.782_771_8 * middle - 0.808_675_8 * short,
    ])
}

#[cfg(test)]
mod tests {
    use volee_proto::plumage::{Hue, Plumage};

    use super::*;
    use crate::motion::{SHADES, frame_floor, shade};
    use crate::theme::{Appearance, Palette, activate, all};

    fn wears(coat: Hue) -> UiAgent {
        UiAgent {
            plumage: Some(Plumage {
                coat,
                scarf: None,
                cap: false,
            }),
            ..UiAgent::default()
        }
    }

    #[test]
    fn no_coat_is_taken_for_the_red_of_any_theme() {
        for theme in all(&[]) {
            for terminal in [Appearance::Dark, Appearance::Light] {
                activate(theme.palette(terminal));
                let mut kept = 0;
                for hue in Hue::ALL {
                    let agent = wears(hue);
                    for color in [coat(&agent), pale(&agent)] {
                        let far = gap(color, Role::Red.into());
                        assert!(far >= APART, "{}: {hue:?} is at {far}", theme.id);
                    }
                    kept += usize::from(own(&agent).is_some());
                }
                // Most agents still have a color of their own.
                assert!(kept >= 6, "{}: only {kept} coats left", theme.id);
            }
        }
        activate(Palette::default());
    }

    /// The frame of an agent that says nothing is not that of finished work, nor of
    /// an opinion asked for. Its name keeps its color.
    #[test]
    fn no_faint_frame_is_the_green_or_the_yellow_of_a_state() {
        for theme in all(&[]) {
            for terminal in [Appearance::Dark, Appearance::Light] {
                activate(theme.palette(terminal));
                let mut kept = 0;
                for hue in Hue::ALL {
                    let agent = wears(hue);
                    if pale(&agent) == theme::FAINT.into() {
                        continue;
                    }
                    kept += 1;
                    assert_eq!(pale(&agent), faint(coat(&agent)));
                    for state in [Role::Green, Role::Yellow] {
                        let far = gap(coat(&agent), state.into());
                        assert!(far >= TOLD, "{}: {hue:?} is at {far}", theme.id);
                    }
                }
                for hue in [Hue::Green, Hue::Yellow] {
                    assert_eq!(pale(&wears(hue)), theme::FAINT.into(), "{}", theme.id);
                }
                assert!(kept >= 4, "{}: only {kept} frames left", theme.id);
            }
        }
        activate(Palette::default());
    }

    /// Red says that somebody waits: at every step of its pulse, no agent at rest
    /// has a frame like it, and the pulse is still seen.
    #[test]
    fn the_red_that_pulses_is_never_a_faint_frame() {
        let agents: Vec<UiAgent> = Hue::ALL.map(wears).into_iter().collect();
        let agents = [agents, vec![UiAgent::default()]].concat();
        for theme in all(&[]) {
            for terminal in [Appearance::Dark, Appearance::Light] {
                activate(theme.palette(terminal));
                let red = Color::from(Role::Red);
                for step in 0..=SHADES {
                    let at = f32::from(step) / f32::from(SHADES);
                    let shade = shade(red, frame_floor(), at);
                    for agent in &agents {
                        let far = gap(shade, pale(agent));
                        let coat = agent.plumage.map(|plumage| plumage.coat);
                        assert!(far >= 0.08, "{} {step}: {coat:?} is at {far}", theme.id);
                    }
                }
                let breath = gap(shade(red, frame_floor(), 0.0), red);
                // On a light ground a small change is harder to see.
                let least = if theme::on_light() { 0.09 } else { 0.04 };
                assert!(breath >= least, "{}: only {breath}", theme.id);
            }
        }
        activate(Palette::default());
    }

    #[test]
    fn an_agent_without_a_coat_is_gray() {
        activate(Palette::default());
        let agent = UiAgent::default();
        assert_eq!(coat(&agent), theme::DIM.into());
        assert_eq!(pale(&agent), theme::FAINT.into());
        assert_eq!(coat(&wears(Hue::Blue)), theme::hue(Hue::Blue));
        assert_ne!(pale(&wears(Hue::Blue)), coat(&wears(Hue::Blue)));
    }
}
