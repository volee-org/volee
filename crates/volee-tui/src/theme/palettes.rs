//! The themes volee ships. The color values below come from the projects
//! named above each group; their notices are in `THIRD-PARTY-NOTICES.md`.

use ratatui::style::Color;

use super::{Appearance, Palette};

const fn rgb(hex: u32) -> Color {
    // The three bytes of the number.
    #[allow(clippy::cast_possible_truncation)]
    Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Text, dim, faint, selection, section, red, green, blue, orange, yellow,
/// background.
const fn palette(appearance: Appearance, c: [u32; 11]) -> Palette {
    Palette {
        appearance,
        text: rgb(c[0]),
        dim: rgb(c[1]),
        faint: rgb(c[2]),
        lavender: rgb(c[3]),
        mauve: rgb(c[4]),
        red: rgb(c[5]),
        green: rgb(c[6]),
        blue: rgb(c[7]),
        peach: rgb(c[8]),
        yellow: rgb(c[9]),
        base: rgb(c[10]),
    }
}

const fn dark(c: [u32; 11]) -> Palette {
    palette(Appearance::Dark, c)
}

const fn light(c: [u32; 11]) -> Palette {
    palette(Appearance::Light, c)
}

/// The colors volee had before themes: Catppuccin Mocha (MIT, see below) with
/// a brighter secondary text.
pub const CLASSIC: Palette = dark([
    0x00cd_d6f4,
    0x0093_99b2,
    0x0058_5b70,
    0x00b4_befe,
    0x00cb_a6f7,
    0x00f3_8ba8,
    0x00a6_e3a1,
    0x0089_b4fa,
    0x00fa_b387,
    0x00f9_e2af,
    0x001e_1e2e,
]);

// Catppuccin, https://github.com/catppuccin/palette
// Copyright (c) 2021 Catppuccin. MIT License.
pub(crate) const LATTE: Palette = light([
    0x004c_4f69,
    0x006c_6f85,
    0x00ac_b0be,
    0x0072_87fd,
    0x0088_39ef,
    0x00d2_0f39,
    0x0040_a02b,
    0x001e_66f5,
    0x00fe_640b,
    0x00df_8e1d,
    0x00ef_f1f5,
]);
const FRAPPE: Palette = dark([
    0x00c6_d0f5,
    0x00a5_adce,
    0x0062_6880,
    0x00ba_bbf1,
    0x00ca_9ee6,
    0x00e7_8284,
    0x00a6_d189,
    0x008c_aaee,
    0x00ef_9f76,
    0x00e5_c890,
    0x0030_3446,
]);
const MACCHIATO: Palette = dark([
    0x00ca_d3f5,
    0x00a5_adcb,
    0x005b_6078,
    0x00b7_bdf8,
    0x00c6_a0f6,
    0x00ed_8796,
    0x00a6_da95,
    0x008a_adf4,
    0x00f5_a97f,
    0x00ee_d49f,
    0x0024_273a,
]);
const MOCHA: Palette = dark([
    0x00cd_d6f4,
    0x00a6_adc8,
    0x0058_5b70,
    0x00b4_befe,
    0x00cb_a6f7,
    0x00f3_8ba8,
    0x00a6_e3a1,
    0x0089_b4fa,
    0x00fa_b387,
    0x00f9_e2af,
    0x001e_1e2e,
]);

// Tokyo Night, https://github.com/tokyo-night/tokyo-night-vscode-theme
// Copyright (c) 2018-present Enkia. MIT License.
const TOKYO_NIGHT: Palette = dark([
    0x00c0_caf5,
    0x0078_7c99,
    0x0041_4868,
    0x007d_cfff,
    0x00bb_9af7,
    0x00f7_768e,
    0x009e_ce6a,
    0x007a_a2f7,
    0x00ff_9e64,
    0x00e0_af68,
    0x001a_1b26,
]);
const TOKYO_NIGHT_LIGHT: Palette = light([
    0x0034_3b58,
    0x006c_6e75,
    0x00a9_aab1,
    0x000f_4b6e,
    0x005a_3e8e,
    0x008c_4351,
    0x0038_5f0d,
    0x0029_59aa,
    0x0096_5027,
    0x008f_5e15,
    0x00e6_e7ed,
]);

// Gruvbox, https://github.com/morhetz/gruvbox
// Copyright (c) Pavel Pertsev. MIT License.
const GRUVBOX_DARK: Palette = dark([
    0x00eb_dbb2,
    0x00a8_9984,
    0x0066_5c54,
    0x008e_c07c,
    0x00d3_869b,
    0x00fb_4934,
    0x00b8_bb26,
    0x0083_a598,
    0x00fe_8019,
    0x00fa_bd2f,
    0x0028_2828,
]);
const GRUVBOX_LIGHT: Palette = light([
    0x003c_3836,
    0x007c_6f64,
    0x00bd_ae93,
    0x0042_7b58,
    0x008f_3f71,
    0x009d_0006,
    0x0079_740e,
    0x0007_6678,
    0x00af_3a03,
    0x00b5_7614,
    0x00fb_f1c7,
]);

// Nord, https://github.com/nordtheme/nord
// Copyright (c) 2016-present Sven Greb. MIT License.
// The secondary text is nord4 toward nord0: Nord has no color between them.
const NORD: Palette = dark([
    0x00d8_dee9,
    0x009d_a3ae,
    0x004c_566a,
    0x0088_c0d0,
    0x00b4_8ead,
    0x00bf_616a,
    0x00a3_be8c,
    0x0081_a1c1,
    0x00d0_8770,
    0x00eb_cb8b,
    0x002e_3440,
]);

// Dracula, https://github.com/dracula/dracula-theme
// Copyright (c) 2023 Dracula Theme. MIT License.
// Dracula has no blue: what works is its cyan, the selection its pink.
const DRACULA: Palette = dark([
    0x00f8_f8f2,
    0x0062_72a4,
    0x0044_475a,
    0x00ff_79c6,
    0x00bd_93f9,
    0x00ff_5555,
    0x0050_fa7b,
    0x008b_e9fd,
    0x00ff_b86c,
    0x00f1_fa8c,
    0x0028_2a36,
]);

/// Id, name and colors, in the order the picker lists them.
pub const SHIPPED: [(&str, &str, Palette); 11] = [
    ("classic", "Classic", CLASSIC),
    ("catppuccin-latte", "Catppuccin Latte", LATTE),
    ("catppuccin-frappe", "Catppuccin Frappé", FRAPPE),
    ("catppuccin-macchiato", "Catppuccin Macchiato", MACCHIATO),
    ("catppuccin-mocha", "Catppuccin Mocha", MOCHA),
    ("tokyo-night", "Tokyo Night", TOKYO_NIGHT),
    ("tokyo-night-light", "Tokyo Night Light", TOKYO_NIGHT_LIGHT),
    ("gruvbox-dark", "Gruvbox Dark", GRUVBOX_DARK),
    ("gruvbox-light", "Gruvbox Light", GRUVBOX_LIGHT),
    ("nord", "Nord", NORD),
    ("dracula", "Dracula", DRACULA),
];
