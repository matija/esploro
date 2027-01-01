use rune::tok;
use rune::{Color, TextStyle};
use rune_kit::syntax::{Syntax, SyntaxTheme};
use rune_kit::{Kit, MenuMetrics};

pub const PACE: f32 = 2.5;

fn c(hex: &str) -> Color {
    rune::hex(hex).unwrap_or(Color::WHITE)
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color,
    pub sidebar: Color,
    pub inset: Color,
    pub hover: Color,
    pub selected: Color,
    pub control: Color,
    pub separator: Color,
    pub border_subtle: Color,
    pub border_strong: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_tertiary: Color,
    pub inverse: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_subtle: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub keyword: Color,
    pub type_color: Color,
    pub string: Color,
    pub number: Color,
    pub enum_color: Color,
    pub special: Color,
    pub operator: Color,
    pub comment: Color,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            dark,
            bg: c("#1b1c20"),
            sidebar: c("#16171b"),
            inset: c("#22242a"),
            hover: c("#292c32"),
            selected: c("#343842"),
            control: c("#2a2d34"),
            separator: c("#393b42"),
            border_subtle: c("#303239"),
            border_strong: c("#565b68"),
            text: c("#f0f1f5"),
            text_secondary: c("#bdc2cd"),
            text_tertiary: c("#a0a7b6"),
            inverse: c("#111827"),
            accent: c("#81afff"),
            accent_hover: c("#a6c8ff"),
            accent_subtle: c("#263851"),
            success: c("#67d89b"),
            warning: c("#ffbf55"),
            danger: c("#ff858c"),
            keyword: c("#c29dff"),
            type_color: c("#ffbf68"),
            string: c("#65d39b"),
            number: c("#70cfea"),
            enum_color: c("#ffa36c"),
            special: c("#ff858c"),
            operator: c("#b4a1ff"),
            comment: c("#a0a7b6"),
        }
    } else {
        Palette {
            dark,
            bg: c("#ffffff"),
            sidebar: c("#f8f8fb"),
            inset: c("#f7f8fa"),
            hover: c("#eff1f5"),
            selected: c("#e6e9f0"),
            control: c("#f0f2f6"),
            separator: c("#dfe2e8"),
            border_subtle: c("#eceef2"),
            border_strong: c("#c7ccd5"),
            text: c("#18191d"),
            text_secondary: c("#515662"),
            text_tertiary: c("#5e6572"),
            inverse: c("#ffffff"),
            accent: c("#2256db"),
            accent_hover: c("#1945bd"),
            accent_subtle: c("#e7efff"),
            success: c("#116f40"),
            warning: c("#945000"),
            danger: c("#b92339"),
            keyword: c("#6733b5"),
            type_color: c("#93500a"),
            string: c("#116f46"),
            number: c("#006780"),
            enum_color: c("#a24309"),
            special: c("#b92339"),
            operator: c("#603bb1"),
            comment: c("#5e6572"),
        }
    }
}

pub fn accent(dark: bool) -> Color {
    palette(dark).accent
}

pub fn body() -> TextStyle {
    TextStyle::new(13.0, 400.0)
}

pub fn label() -> TextStyle {
    TextStyle::new(12.0, 500.0)
}

pub fn title() -> TextStyle {
    TextStyle::new(14.0, 600.0)
}

pub fn display() -> TextStyle {
    TextStyle::new(20.0, 600.0)
}

pub fn page_title() -> TextStyle {
    TextStyle::new(17.0, 600.0)
}

pub fn body_small() -> TextStyle {
    TextStyle::new(12.0, 400.0)
}

pub fn body_medium() -> TextStyle {
    TextStyle::new(13.0, 500.0)
}

pub fn bar_title() -> TextStyle {
    TextStyle::new(15.0, 600.0)
}

pub fn row_title() -> TextStyle {
    TextStyle::new(13.0, 600.0)
}

pub fn mono(size: f32) -> TextStyle {
    TextStyle::new(size, 400.0).mono()
}

pub fn mono_medium(size: f32) -> TextStyle {
    TextStyle::new(size, 500.0).mono()
}

pub fn mono_data(size: f32) -> TextStyle {
    TextStyle {
        features: "'tnum' 1",
        ..mono(size)
    }
}

pub fn kit(dark: bool) -> Kit {
    let p = palette(dark);
    let mut k = Kit::neutral(dark);
    k.c.bg_base = p.bg;
    k.c.bg_deep = p.sidebar;
    k.c.page = p.bg;
    k.c.layer_01 = p.sidebar;
    k.c.layer_02 = p.inset;
    k.c.layer_03 = p.selected;
    k.c.layer_04 = p.selected;
    k.c.bg_accent = p.accent;
    k.c.text_base = p.text;
    k.c.text_muted = p.text_secondary;
    k.c.text_faint = p.text_tertiary;
    k.c.text_accent = p.accent;
    k.c.text_inverse = p.inverse;
    k.c.icon_base = p.text;
    k.c.icon_muted = p.text_secondary;
    k.c.icon_faint = p.text_tertiary;
    k.c.icon_accent = p.accent;
    k.c.border_base = p.separator;
    k.c.border_weak = p.separator;
    k.c.border_muted = p.separator;
    k.c.border_strong = p.border_strong;
    k.c.border_focus = p.accent;
    k.c.border_hover = p.border_strong;
    k.c.border_active = p.accent;
    k.c.hover = p.hover;
    k.c.pressed = p.selected;
    k.c.surface_base = p.bg;
    k.c.surface_weak = p.sidebar;
    k.c.surface_hover = p.hover;
    k.c.surface_raised = p.bg;
    k.c.surface_float = p.bg;
    k.c.danger.fg = p.danger;
    k.c.danger.bg = p.danger.alpha(0.12);
    k.c.danger.border = p.danger.alpha(0.28);
    k.c.danger.icon = p.danger;
    k.c.success.fg = p.success;
    k.c.success.bg = p.success.alpha(0.12);
    k.c.success.border = p.success.alpha(0.28);
    k.c.success.icon = p.success;
    k.c.warning.fg = p.warning;
    k.c.warning.bg = p.warning.alpha(0.12);
    k.c.warning.border = p.warning.alpha(0.28);
    k.c.warning.icon = p.warning;
    k.ty.mono = TextStyle::new(12.0, 400.0).mono();
    k.ty.text_small = TextStyle::new(12.0, 400.0);
    k.ty.text_small_medium = TextStyle::new(12.0, 500.0);
    k.metrics.menu = Some(MenuMetrics {
        padding: 4.0,
        separator_above: 4.0,
        separator_below: 4.0,
        fill: Some(p.bg),
        ..MenuMetrics::kit(&k)
    });
    k
}

pub fn syntax(dark: bool) -> SyntaxTheme {
    let p = palette(dark);
    SyntaxTheme::neutral(dark)
        .with(Syntax::Keyword, p.keyword)
        .with(Syntax::String, p.string)
        .with(Syntax::Number, p.number)
        .with(Syntax::Type, p.type_color)
        .with(Syntax::Function, p.operator)
        .with(Syntax::Property, p.text)
        .with(Syntax::Operator, p.operator)
        .with(Syntax::Punctuation, p.text_secondary)
        .with(Syntax::Comment, p.comment)
        .with(Syntax::Variable, p.text)
        .with(Syntax::Attribute, p.type_color)
        .with(Syntax::Regex, p.number)
}

pub fn tok_theme(dark: bool) -> tok::Theme {
    let p = palette(dark);
    let defaults = tok::theme(dark);
    tok::Theme {
        bg: p.bg,
        card: p.bg,
        card_border: p.separator,
        text: p.text,
        text_secondary: p.text_secondary,
        separator: p.separator,
        hover: p.hover,
        press: p.selected,
        ..defaults
    }
}
