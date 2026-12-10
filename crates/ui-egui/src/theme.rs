//! Theme design tokens and egui visual styling for encoderCraft.

use craft_theme::{ContrastChoice, ModeChoice};
use egui::{Color32, CornerRadius, FontId, Stroke, TextStyle, Theme, Visuals};
use serde::{Deserialize, Serialize};

/// Supported UI brightness levels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Brightness {
    #[default]
    Dark,
    MediumDark,
    Light,
    HighContrast,
    /// The operating system's light or dark mode: [`Brightness::Light`] or [`Brightness::Dark`].
    System,
}

impl Brightness {
    /// The palette this choice shows when the system is in dark mode (`system_dark`) or not. Only
    /// [`Brightness::System`] depends on the system.
    pub fn resolve(self, system_dark: bool) -> Brightness {
        match self {
            Brightness::System if system_dark => Brightness::Dark,
            Brightness::System => Brightness::Light,
            fixed => fixed,
        }
    }

    /// The mode the craft-ui runtime draws its parts in, so they match encoderCraft's own panels.
    pub fn mode(self) -> ModeChoice {
        match self {
            Brightness::System => ModeChoice::System,
            Brightness::Light => ModeChoice::Light,
            Brightness::Dark | Brightness::MediumDark | Brightness::HighContrast => ModeChoice::Dark,
        }
    }

    /// The contrast the craft-ui runtime draws its parts in.
    pub fn contrast(self) -> ContrastChoice {
        if self == Brightness::HighContrast { ContrastChoice::High } else { ContrastChoice::Standard }
    }
}

/// Whether the operating system is in dark mode, as the craft-ui runtime reads it on `ctx` (the windowing
/// integration's report, updated when the user switches). Light when the system gives no answer.
pub fn system_is_dark(ctx: &egui::Context) -> bool {
    craft_ui::runtime::env::RootEnv::new().mode(ModeChoice::System).resolved(ctx).mode == craft_theme::Mode::Dark
}

/// Color tokens used throughout all encoderCraft UI panels.
#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub dark: bool,
    pub bg_app: Color32,
    pub bg_panel: Color32,
    pub bg_panel_darker: Color32,
    pub bg_surface: Color32,
    pub bg_surface_hover: Color32,
    pub bg_surface_active: Color32,
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_dim: Color32,
    pub accent_primary: Color32,
    pub accent_hover: Color32,
    pub status_queued: Color32,
    pub status_processing: Color32,
    pub status_completed: Color32,
    pub status_failed: Color32,
    pub status_paused: Color32,
    pub status_cancelled: Color32,
    pub icon: Color32,
    pub icon_active: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub radius_sm: f32,
    pub panel_inset: f32,
    pub toolbar_gap: f32,
    pub row_height: f32,
    pub section_gap: f32,
}

impl Tokens {
    /// Return the standardized margin for dock panel contents.
    pub fn panel_margin(&self) -> egui::Margin {
        egui::Margin::same(self.panel_inset as i8)
    }

    /// Dark theme tokens matching ArtCraft standards.
    pub fn dark() -> Self {
        Self {
            dark: true,
            bg_app: Color32::from_rgb(27, 27, 27),
            bg_panel: Color32::from_rgb(35, 35, 35),
            bg_panel_darker: Color32::from_rgb(26, 26, 26),
            bg_surface: Color32::from_rgb(45, 45, 45),
            bg_surface_hover: Color32::from_rgb(58, 58, 58),
            bg_surface_active: Color32::from_rgb(68, 68, 68),
            border_subtle: Color32::from_rgb(56, 56, 56),
            border_strong: Color32::from_rgb(84, 84, 84),
            text_primary: Color32::from_rgb(232, 232, 232),
            text_secondary: Color32::from_rgb(176, 176, 176),
            text_dim: Color32::from_rgb(128, 128, 128),
            accent_primary: Color32::from_rgb(14, 134, 255),
            accent_hover: Color32::from_rgb(45, 155, 255),
            status_queued: Color32::from_rgb(140, 140, 150),
            status_processing: Color32::from_rgb(255, 179, 0),
            status_completed: Color32::from_rgb(52, 199, 89),
            status_failed: Color32::from_rgb(255, 69, 58),
            status_paused: Color32::from_rgb(175, 82, 222),
            status_cancelled: Color32::from_rgb(100, 100, 110),
            icon: Color32::from_rgb(180, 180, 190),
            icon_active: Color32::from_rgb(14, 134, 255),
            hover: Color32::from_rgb(52, 52, 58),
            pressed: Color32::from_rgb(60, 60, 68),
            radius_sm: 4.0,
            panel_inset: 8.0,
            toolbar_gap: 4.0,
            row_height: 22.0,
            section_gap: 6.0,
        }
    }

    /// High contrast tokens for enhanced accessibility.
    pub fn high_contrast() -> Self {
        Self {
            dark: true,
            bg_app: Color32::BLACK,
            bg_panel: Color32::from_rgb(12, 12, 12),
            bg_panel_darker: Color32::BLACK,
            bg_surface: Color32::from_rgb(24, 24, 24),
            bg_surface_hover: Color32::from_rgb(40, 40, 40),
            bg_surface_active: Color32::from_rgb(60, 60, 60),
            border_subtle: Color32::WHITE,
            border_strong: Color32::YELLOW,
            text_primary: Color32::WHITE,
            text_secondary: Color32::from_rgb(220, 220, 220),
            text_dim: Color32::from_rgb(160, 160, 160),
            accent_primary: Color32::YELLOW,
            accent_hover: Color32::from_rgb(255, 255, 100),
            status_queued: Color32::WHITE,
            status_processing: Color32::YELLOW,
            status_completed: Color32::GREEN,
            status_failed: Color32::RED,
            status_paused: Color32::from_rgb(255, 180, 255),
            status_cancelled: Color32::GRAY,
            icon: Color32::WHITE,
            icon_active: Color32::YELLOW,
            hover: Color32::from_rgb(40, 40, 40),
            pressed: Color32::from_rgb(60, 60, 60),
            radius_sm: 2.0,
            panel_inset: 8.0,
            toolbar_gap: 4.0,
            row_height: 22.0,
            section_gap: 6.0,
        }
    }

    /// Medium Dark theme tokens matching Adobe Media Encoder 2026 default layout.
    pub fn medium_dark() -> Self {
        Self {
            dark: true,
            bg_app: Color32::from_rgb(33, 33, 33),
            bg_panel: Color32::from_rgb(45, 45, 45),
            bg_panel_darker: Color32::from_rgb(36, 36, 36),
            bg_surface: Color32::from_rgb(54, 54, 54),
            bg_surface_hover: Color32::from_rgb(66, 66, 66),
            bg_surface_active: Color32::from_rgb(76, 76, 76),
            border_subtle: Color32::from_rgb(36, 36, 36),
            border_strong: Color32::from_rgb(72, 72, 72),
            text_primary: Color32::from_rgb(235, 235, 235),
            text_secondary: Color32::from_rgb(180, 180, 180),
            text_dim: Color32::from_rgb(132, 132, 132),
            accent_primary: Color32::from_rgb(14, 134, 255),
            accent_hover: Color32::from_rgb(45, 155, 255),
            status_queued: Color32::from_rgb(140, 140, 150),
            status_processing: Color32::from_rgb(255, 179, 0),
            status_completed: Color32::from_rgb(52, 199, 89),
            status_failed: Color32::from_rgb(255, 69, 58),
            status_paused: Color32::from_rgb(175, 82, 222),
            status_cancelled: Color32::from_rgb(100, 100, 110),
            icon: Color32::from_rgb(190, 190, 200),
            icon_active: Color32::from_rgb(14, 134, 255),
            hover: Color32::from_rgb(58, 58, 64),
            pressed: Color32::from_rgb(68, 68, 76),
            radius_sm: 4.0,
            panel_inset: 8.0,
            toolbar_gap: 4.0,
            row_height: 22.0,
            section_gap: 6.0,
        }
    }

    /// Light theme tokens.
    pub fn light() -> Self {
        let mut d = Self::dark();
        d.dark = false;
        d.bg_app = Color32::from_rgb(240, 240, 245);
        d.bg_panel = Color32::from_rgb(255, 255, 255);
        d.bg_panel_darker = Color32::from_rgb(230, 230, 235);
        d.bg_surface = Color32::from_rgb(245, 245, 250);
        d.border_subtle = Color32::from_rgb(210, 210, 220);
        d.text_primary = Color32::from_rgb(20, 20, 25);
        d.text_secondary = Color32::from_rgb(80, 80, 90);
        d.text_dim = Color32::from_rgb(130, 130, 140);
        d
    }

    pub fn for_brightness(b: Brightness) -> Self {
        match b {
            Brightness::Dark => Self::dark(),
            Brightness::MediumDark => Self::medium_dark(),
            Brightness::Light => Self::light(),
            Brightness::HighContrast => Self::high_contrast(),
            // Resolve a `System` choice first (`Brightness::resolve`); unresolved it shows the default palette.
            Brightness::System => Self::dark(),
        }
    }
}

/// Applies theme tokens to the egui Context.
pub fn apply_theme(ctx: &egui::Context, tokens: &Tokens) {
    // egui keeps one style per theme and otherwise follows the system's: show the theme the tokens are for, so
    // these visuals are the ones in use and `dark_mode` agrees with the palette.
    let theme = if tokens.dark { Theme::Dark } else { Theme::Light };
    if ctx.theme() != theme {
        ctx.set_theme(theme);
    }
    let mut v = if tokens.dark { Visuals::dark() } else { Visuals::light() };
    let r = CornerRadius::same(4);

    v.panel_fill = tokens.bg_panel;
    v.window_fill = tokens.bg_panel;
    v.extreme_bg_color = tokens.bg_panel_darker;
    v.faint_bg_color = tokens.bg_surface;
    v.window_stroke = Stroke::new(1.0, tokens.border_subtle);
    v.window_corner_radius = r;
    v.menu_corner_radius = r;

    v.widgets.noninteractive.bg_fill = tokens.bg_panel;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, tokens.border_subtle);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, tokens.text_secondary);

    v.widgets.inactive.bg_fill = tokens.bg_surface;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, tokens.border_subtle);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, tokens.text_primary);
    v.widgets.inactive.corner_radius = r;

    v.widgets.hovered.bg_fill = tokens.bg_surface_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, tokens.border_strong);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, tokens.text_primary);
    v.widgets.hovered.corner_radius = r;

    v.widgets.active.bg_fill = tokens.bg_surface_active;
    v.widgets.active.bg_stroke = Stroke::new(1.0, tokens.accent_primary);
    v.widgets.active.fg_stroke = Stroke::new(1.0, tokens.text_primary);
    v.widgets.active.corner_radius = r;

    v.selection.bg_fill = tokens.accent_primary;
    v.selection.stroke = Stroke::new(1.0, tokens.text_primary);
    v.override_text_color = Some(tokens.text_primary);

    ctx.set_visuals(v);

    let text_styles: std::collections::BTreeMap<TextStyle, FontId> = [
        (TextStyle::Small, FontId::proportional(11.0)),
        (TextStyle::Body, FontId::proportional(12.5)),
        (TextStyle::Button, FontId::proportional(12.0)),
        (TextStyle::Heading, FontId::proportional(16.0)),
        (TextStyle::Monospace, FontId::monospace(12.0)),
    ]
    .into();

    ctx.global_style_mut(|s| {
        s.text_styles = text_styles;
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(8.0, 3.0);
        s.spacing.interact_size.y = 20.0;
        s.spacing.menu_margin = egui::Margin::symmetric(6, 4);
        s.right_to_left = crate::i18n::is_rtl();
    });
}

/// Vertical layout scope that preserves `Align::Max` in RTL mode (instead of `ui.vertical`,
/// which resets `cross_align` to `Align::Min`) and `Align::Min` in LTR mode.
pub(crate) fn vertical<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    let rtl = ui.layout().cross_align() == egui::Align::Max || ui.style().right_to_left;
    ui.with_layout(interface_layout(rtl), add_contents)
}

/// Top-level vertical layout direction for the application interface.
/// Right-to-left languages lay out from the trailing edge (`Align::Max`),
/// while media coordinate systems can explicitly opt back into LTR.
pub(crate) fn interface_layout(rtl: bool) -> egui::Layout {
    egui::Layout::top_down(if rtl { egui::Align::Max } else { egui::Align::Min })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_theme_is_neutral_grey_without_accent_fills() {
        for t in [Tokens::dark(), Tokens::medium_dark()] {
            for c in [t.bg_app, t.bg_panel, t.bg_panel_darker, t.bg_surface, t.border_subtle] {
                assert!(c.r() == c.g() && c.g() == c.b(), "{c:?} must be neutral grey");
            }
            assert!(t.bg_panel_darker.r() > 16 && t.bg_panel.r() < 60);
            assert_ne!(t.accent_primary, Color32::YELLOW);
        }
    }

    #[test]
    fn craft_ui_parts_use_the_same_mode_as_the_palette() {
        for choice in [Brightness::Dark, Brightness::MediumDark, Brightness::Light, Brightness::HighContrast, Brightness::System] {
            for system_dark in [false, true] {
                let shown = choice.resolve(system_dark);
                let palette_dark = Tokens::for_brightness(shown).dark;
                let parts_dark = match choice.mode() {
                    ModeChoice::System => system_dark,
                    mode => mode == ModeChoice::Dark,
                };
                assert_eq!(palette_dark, parts_dark, "{choice:?} with a {} system", if system_dark { "dark" } else { "light" });
            }
        }
    }

    #[test]
    fn only_the_system_choice_follows_the_system() {
        assert_ne!(Brightness::System.resolve(true), Brightness::System.resolve(false));
        for fixed in [Brightness::Dark, Brightness::MediumDark, Brightness::Light, Brightness::HighContrast] {
            assert_eq!(fixed.resolve(true), fixed.resolve(false), "{fixed:?}");
        }
    }

    #[test]
    fn default_brightness_is_dark() {
        assert_eq!(Brightness::default(), Brightness::Dark);
    }

    #[test]
    fn tokens_provide_consistent_panel_spacing() {
        let t = Tokens::dark();
        assert_eq!(t.panel_inset, 8.0);
        assert_eq!(t.toolbar_gap, 4.0);
        assert_eq!(t.row_height, 22.0);
        assert_eq!(t.section_gap, 6.0);
        assert_eq!(t.panel_margin(), egui::Margin::same(8));

        let hc = Tokens::high_contrast();
        assert_eq!(hc.panel_margin(), egui::Margin::same(8));

        let light = Tokens::for_brightness(Brightness::Light);
        assert_eq!(light.panel_margin(), egui::Margin::same(8));
    }

    #[test]
    fn rtl_root_mirrors_horizontal_control_order() {
        let ctx = egui::Context::default();
        let mut rtl_positions = Vec::new();
        let mut ltr_positions = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.with_layout(interface_layout(true), |ui| {
                vertical(ui, |ui| {
                    ui.horizontal(|ui| {
                        rtl_positions.push(ui.button("first").rect.center().x);
                        rtl_positions.push(ui.button("second").rect.center().x);
                    });
                });
            });
            ui.with_layout(interface_layout(false), |ui| {
                vertical(ui, |ui| {
                    ui.horizontal(|ui| {
                        ltr_positions.push(ui.button("first").rect.center().x);
                        ltr_positions.push(ui.button("second").rect.center().x);
                    });
                });
            });
        });
        output.textures_delta.clear();
        assert!(rtl_positions[0] > rtl_positions[1], "RTL vertical scope must preserve horizontal mirroring: {rtl_positions:?}");
        assert!(ltr_positions[0] < ltr_positions[1], "LTR vertical scope must preserve left-to-right order: {ltr_positions:?}");
    }
}
