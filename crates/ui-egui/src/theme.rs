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
    pub warning: Color32,
    pub close_danger: Color32,
    pub close_danger_ink: Color32,
    pub canvas_bg: Color32,
    pub canvas_audio_bg: Color32,
    pub canvas_doc_bg: Color32,
    pub canvas_vector_bg: Color32,
    pub canvas_3d_bg: Color32,
    pub canvas_grid: Color32,
    pub canvas_overlay_mask: Color32,
    pub canvas_overlay_line: Color32,
    pub canvas_paper: Color32,
    pub canvas_paper_border: Color32,
    pub canvas_paper_text: Color32,
    pub canvas_paper_text_dim: Color32,
    pub canvas_shadow: Color32,
    pub badge_timecode: Color32,
    pub badge_name: Color32,
    pub badge_watermark: Color32,
    pub badge_limiter: Color32,
    pub badge_conform: Color32,
    pub media_video: Color32,
    pub media_audio: Color32,
    pub media_image: Color32,
    pub media_document: Color32,
    pub media_spatial: Color32,
    pub media_sequence: Color32,
    pub media_badge_fg: Color32,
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
            warning: Color32::from_rgb(232, 160, 48),
            close_danger: Color32::from_rgb(196, 20, 36),
            close_danger_ink: Color32::WHITE,
            canvas_bg: Color32::BLACK,
            canvas_audio_bg: Color32::from_rgb(18, 20, 24),
            canvas_doc_bg: Color32::from_rgb(26, 28, 32),
            canvas_vector_bg: Color32::from_rgb(24, 25, 28),
            canvas_3d_bg: Color32::from_rgb(18, 19, 22),
            canvas_grid: Color32::from_rgb(35, 38, 44),
            canvas_overlay_mask: Color32::from_black_alpha(150),
            canvas_overlay_line: Color32::WHITE,
            canvas_paper: Color32::from_rgb(248, 248, 250),
            canvas_paper_border: Color32::from_rgb(190, 192, 198),
            canvas_paper_text: Color32::from_rgb(20, 22, 28),
            canvas_paper_text_dim: Color32::from_rgb(90, 96, 106),
            canvas_shadow: Color32::from_black_alpha(80),
            badge_timecode: Color32::from_rgb(255, 200, 50),
            badge_name: Color32::from_rgb(100, 220, 255),
            badge_watermark: Color32::from_rgb(200, 255, 100),
            badge_limiter: Color32::from_rgb(255, 120, 120),
            badge_conform: Color32::from_rgb(200, 150, 255),
            // Solid badge fills tuned for >= 4.5:1 contrast with white text.
            media_video: Color32::from_rgb(12, 102, 204),
            media_audio: Color32::from_rgb(26, 118, 46),
            media_image: Color32::from_rgb(138, 86, 0),
            media_document: Color32::from_rgb(112, 62, 196),
            media_spatial: Color32::from_rgb(22, 112, 124),
            media_sequence: Color32::from_rgb(142, 42, 148),
            media_badge_fg: Color32::WHITE,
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
            warning: Color32::YELLOW,
            close_danger: Color32::from_rgb(196, 0, 24),
            close_danger_ink: Color32::WHITE,
            canvas_bg: Color32::BLACK,
            canvas_audio_bg: Color32::BLACK,
            canvas_doc_bg: Color32::BLACK,
            canvas_vector_bg: Color32::BLACK,
            canvas_3d_bg: Color32::BLACK,
            canvas_grid: Color32::from_rgb(90, 90, 90),
            canvas_overlay_mask: Color32::from_black_alpha(190),
            canvas_overlay_line: Color32::YELLOW,
            canvas_paper: Color32::WHITE,
            canvas_paper_border: Color32::BLACK,
            canvas_paper_text: Color32::BLACK,
            canvas_paper_text_dim: Color32::from_rgb(40, 40, 40),
            canvas_shadow: Color32::from_black_alpha(120),
            badge_timecode: Color32::YELLOW,
            badge_name: Color32::from_rgb(120, 240, 255),
            badge_watermark: Color32::from_rgb(160, 255, 120),
            badge_limiter: Color32::from_rgb(255, 120, 120),
            badge_conform: Color32::from_rgb(255, 180, 255),
            media_video: Color32::from_rgb(0, 74, 173),
            media_audio: Color32::from_rgb(0, 100, 32),
            media_image: Color32::from_rgb(120, 72, 0),
            media_document: Color32::from_rgb(88, 36, 172),
            media_spatial: Color32::from_rgb(0, 96, 108),
            media_sequence: Color32::from_rgb(128, 16, 128),
            media_badge_fg: Color32::WHITE,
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
            warning: Color32::from_rgb(232, 160, 48),
            close_danger: Color32::from_rgb(196, 20, 36),
            close_danger_ink: Color32::WHITE,
            canvas_bg: Color32::BLACK,
            canvas_audio_bg: Color32::from_rgb(18, 20, 24),
            canvas_doc_bg: Color32::from_rgb(28, 30, 35),
            canvas_vector_bg: Color32::from_rgb(24, 25, 28),
            canvas_3d_bg: Color32::from_rgb(20, 21, 24),
            canvas_grid: Color32::from_rgb(42, 45, 52),
            canvas_overlay_mask: Color32::from_black_alpha(150),
            canvas_overlay_line: Color32::WHITE,
            canvas_paper: Color32::from_rgb(248, 248, 250),
            canvas_paper_border: Color32::from_rgb(190, 192, 198),
            canvas_paper_text: Color32::from_rgb(20, 22, 28),
            canvas_paper_text_dim: Color32::from_rgb(90, 96, 106),
            canvas_shadow: Color32::from_black_alpha(80),
            badge_timecode: Color32::from_rgb(255, 200, 50),
            badge_name: Color32::from_rgb(100, 220, 255),
            badge_watermark: Color32::from_rgb(200, 255, 100),
            badge_limiter: Color32::from_rgb(255, 120, 120),
            badge_conform: Color32::from_rgb(200, 150, 255),
            media_video: Color32::from_rgb(12, 102, 204),
            media_audio: Color32::from_rgb(26, 118, 46),
            media_image: Color32::from_rgb(138, 86, 0),
            media_document: Color32::from_rgb(112, 62, 196),
            media_spatial: Color32::from_rgb(22, 112, 124),
            media_sequence: Color32::from_rgb(142, 42, 148),
            media_badge_fg: Color32::WHITE,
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
        d.text_secondary = Color32::from_rgb(72, 72, 82);
        d.text_dim = Color32::from_rgb(100, 100, 112);
        d.warning = Color32::from_rgb(146, 84, 0);
        d.canvas_bg = Color32::from_rgb(28, 30, 34);
        d.canvas_doc_bg = Color32::from_rgb(226, 228, 234);
        d.canvas_vector_bg = Color32::from_rgb(232, 234, 240);
        d.canvas_audio_bg = Color32::from_rgb(24, 26, 30);
        d.canvas_3d_bg = Color32::from_rgb(32, 34, 40);
        d.badge_timecode = Color32::from_rgb(255, 200, 50);
        d.badge_name = Color32::from_rgb(100, 220, 255);
        d.badge_watermark = Color32::from_rgb(200, 255, 100);
        d.badge_limiter = Color32::from_rgb(255, 120, 120);
        d.badge_conform = Color32::from_rgb(200, 150, 255);
        d.icon = Color32::from_rgb(56, 56, 68);
        d.hover = Color32::from_rgb(220, 222, 230);
        d.pressed = Color32::from_rgb(202, 205, 216);
        d
    }

    /// Semantic accent color for a sibling ArtCraft application label.
    pub fn app_accent(&self, app_name: &str) -> Color32 {
        match app_name.to_lowercase().as_str() {
            s if s.contains("film") => Color32::from_rgb(99, 102, 241),
            s if s.contains("effect") => Color32::from_rgb(168, 85, 247),
            s if s.contains("sound") => Color32::from_rgb(34, 197, 94),
            s if s.contains("photo") => Color32::from_rgb(59, 130, 246),
            s if s.contains("vector") => Color32::from_rgb(249, 115, 22),
            s if s.contains("design") => Color32::from_rgb(236, 72, 153),
            s if s.contains("pdf") => Color32::from_rgb(239, 68, 68),
            s if s.contains("fig") => Color32::from_rgb(20, 184, 166),
            s if s.contains("cad") => Color32::from_rgb(6, 182, 212),
            s if s.contains("deck") => Color32::from_rgb(245, 158, 11),
            s if s.contains("solid") => Color32::from_rgb(14, 165, 233),
            s if s.contains("word") => Color32::from_rgb(37, 99, 235),
            s if s.contains("texture") => Color32::from_rgb(217, 119, 6),
            s if s.contains("material") => Color32::from_rgb(180, 83, 9),
            s if s.contains("ani") => Color32::from_rgb(244, 63, 94),
            s if s.contains("grid") => Color32::from_rgb(16, 185, 129),
            s if s.contains("light") => Color32::from_rgb(139, 92, 246),
            _ => self.text_dim,
        }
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

/// Computes the WCAG 2.1 contrast ratio between two opaque colors (range `1.0..=21.0`).
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let lum = |c: Color32| -> f32 {
        let lin = |ch: u8| -> f32 {
            let s = f32::from(ch) / 255.0;
            if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    };
    let la = lum(a);
    let lb = lum(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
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

    #[test]
    fn theme_badge_and_text_contrast_meets_wcag() {
        for (name, t) in
            [("dark", Tokens::dark()), ("medium_dark", Tokens::medium_dark()), ("light", Tokens::light()), ("high_contrast", Tokens::high_contrast())]
        {
            let text_cr = contrast_ratio(t.text_primary, t.bg_panel);
            assert!(text_cr >= 4.5, "{name} text_primary/bg_panel contrast {text_cr:.2} < 4.5");
            let paper_cr = contrast_ratio(t.canvas_paper_text, t.canvas_paper);
            assert!(paper_cr >= 4.5, "{name} canvas_paper_text/canvas_paper contrast {paper_cr:.2} < 4.5");
            let close_cr = contrast_ratio(t.close_danger_ink, t.close_danger);
            assert!(close_cr >= 4.5, "{name} close_danger_ink/close_danger contrast {close_cr:.2} < 4.5");
            for (badge, bg) in [
                ("VID", t.media_video),
                ("AUD", t.media_audio),
                ("IMG", t.media_image),
                ("DOC", t.media_document),
                ("3D", t.media_spatial),
                ("SEQ", t.media_sequence),
            ] {
                let cr = contrast_ratio(t.media_badge_fg, bg);
                assert!(cr >= 4.5, "{name} badge {badge} contrast {cr:.2} < 4.5");
            }
        }
    }
}
