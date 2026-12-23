use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText, Stroke, TextStyle,
    Visuals,
};

pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;

#[derive(Debug, Clone, Copy)]
pub struct ThemeTokens {
    pub dark_mode: bool,
    pub bg_canvas: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub surface_active: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
}

impl ThemeTokens {
    pub fn light() -> Self {
        Self {
            dark_mode: false,
            bg_canvas: Color32::from_rgb(246, 246, 248),
            surface: Color32::from_rgb(255, 255, 255),
            surface_hover: Color32::from_rgb(241, 242, 245),
            surface_active: Color32::from_rgb(232, 234, 239),
            border: Color32::from_rgb(225, 227, 232),
            text_primary: Color32::from_rgb(28, 28, 32),
            text_muted: Color32::from_rgb(104, 108, 118),
            accent: Color32::from_rgb(59, 108, 212),
            accent_hover: Color32::from_rgb(47, 92, 188),
            accent_soft: Color32::from_rgb(238, 242, 250),
            success: Color32::from_rgb(52, 138, 86),
            warning: Color32::from_rgb(176, 112, 32),
            danger: Color32::from_rgb(184, 62, 62),
        }
    }

    pub fn dark() -> Self {
        Self {
            dark_mode: true,
            bg_canvas: Color32::from_rgb(18, 19, 22),
            surface: Color32::from_rgb(26, 27, 31),
            surface_hover: Color32::from_rgb(35, 37, 42),
            surface_active: Color32::from_rgb(44, 47, 54),
            border: Color32::from_rgb(48, 50, 58),
            text_primary: Color32::from_rgb(236, 237, 240),
            text_muted: Color32::from_rgb(148, 153, 164),
            accent: Color32::from_rgb(96, 142, 230),
            accent_hover: Color32::from_rgb(120, 160, 236),
            accent_soft: Color32::from_rgb(34, 41, 56),
            success: Color32::from_rgb(92, 178, 124),
            warning: Color32::from_rgb(212, 162, 74),
            danger: Color32::from_rgb(218, 112, 112),
        }
    }

    pub fn for_mode(dark_mode: bool) -> Self {
        if dark_mode {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn apply(self, ctx: &egui::Context) {
        let mut visuals = if self.dark_mode {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        let radius = CornerRadius::same(6);
        visuals.panel_fill = self.bg_canvas;
        visuals.window_fill = self.surface;
        visuals.extreme_bg_color = if self.dark_mode {
            Color32::from_rgb(21, 22, 26)
        } else {
            Color32::from_rgb(252, 252, 253)
        };
        visuals.faint_bg_color = self.surface_hover;
        visuals.window_corner_radius = CornerRadius::same(8);
        visuals.window_stroke = Stroke::new(1.0_f32, self.border);
        visuals.menu_corner_radius = CornerRadius::same(8);

        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);

        visuals.widgets.noninteractive.bg_fill = self.surface;
        visuals.widgets.noninteractive.weak_bg_fill = self.surface;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.noninteractive.corner_radius = radius;

        visuals.widgets.inactive.bg_fill = self.surface;
        visuals.widgets.inactive.weak_bg_fill = self.surface;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.inactive.corner_radius = radius;

        visuals.widgets.hovered.bg_fill = self.surface_hover;
        visuals.widgets.hovered.weak_bg_fill = self.surface_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.hovered.corner_radius = radius;

        visuals.widgets.active.bg_fill = self.surface_active;
        visuals.widgets.active.weak_bg_fill = self.surface_active;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.active.corner_radius = radius;

        visuals.widgets.open.bg_fill = self.surface_hover;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, self.accent_hover);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.open.corner_radius = radius;

        let mut style = (*ctx.style()).clone();
        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(SPACE_SM, SPACE_SM);
        style.spacing.button_padding = egui::vec2(SPACE_MD, 6.0);
        style.spacing.window_margin = Margin::same(16);
        style.spacing.interact_size.y = 28.0;
        style.spacing.indent = 16.0;

        style
            .text_styles
            .insert(TextStyle::Heading, FontId::new(19.0, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(13.5, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::new(13.0, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::new(11.5, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace));

        ctx.set_style(style);
    }
}

pub fn card_frame(t: ThemeTokens) -> Frame {
    Frame::new()
        .fill(t.surface)
        .stroke(Stroke::new(1.0_f32, t.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(14))
}

pub fn list_item_frame(t: ThemeTokens, selected: bool) -> Frame {
    let (fill, border_color) = if selected {
        (t.accent_soft, t.accent.linear_multiply(0.55))
    } else {
        (t.surface, t.border)
    };
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border_color))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 10))
}

pub fn primary_button(ui: &mut egui::Ui, t: ThemeTokens, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
            .fill(t.accent)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(6)),
    )
}

pub fn danger_button(ui: &mut egui::Ui, t: ThemeTokens, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(t.danger))
            .fill(t.surface)
            .stroke(Stroke::new(1.0_f32, t.border))
            .corner_radius(CornerRadius::same(6)),
    )
}

pub fn danger_button_enabled(
    ui: &mut egui::Ui,
    t: ThemeTokens,
    enabled: bool,
    label: &str,
) -> egui::Response {
    if enabled {
        danger_button(ui, t, label)
    } else {
        ui.add_enabled(
            false,
            egui::Button::new(RichText::new(label).color(t.text_muted))
                .corner_radius(CornerRadius::same(6)),
        )
    }
}

pub fn neutral_tag(ui: &mut egui::Ui, t: ThemeTokens, text: &str) {
    Frame::new()
        .fill(t.surface_hover)
        .stroke(Stroke::new(1.0_f32, t.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(t.text_muted).size(11.0));
        });
}

pub fn status_dot_label(ui: &mut egui::Ui, t: ThemeTokens, text: &str, dot_color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 3.0, dot_color);
        ui.label(RichText::new(text).color(t.text_muted).size(12.0));
    });
}

pub fn section_header(ui: &mut egui::Ui, t: ThemeTokens, title: &str, subtitle: &str) {
    ui.label(
        RichText::new(title)
            .color(t.text_primary)
            .size(14.5)
            .strong(),
    );
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).color(t.text_muted).size(12.0));
    }
}

pub fn muted_label(ui: &mut egui::Ui, t: ThemeTokens, text: &str) {
    ui.label(RichText::new(text).color(t.text_muted).size(12.0));
}

pub fn empty_state(ui: &mut egui::Ui, t: ThemeTokens, title: &str, body: &str) {
    card_frame(t).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add_space(SPACE_SM);
        ui.label(
            RichText::new(title)
                .color(t.text_primary)
                .size(14.0)
                .strong(),
        );
        ui.add_space(SPACE_XS);
        ui.label(RichText::new(body).color(t.text_muted).size(12.5));
        ui.add_space(SPACE_SM);
    });
}
