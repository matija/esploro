use rune::tok;
use rune_kit::Kit;

pub fn accent(dark: bool) -> rune::Color {
    tok::accent(0, dark)
}

pub fn kit(dark: bool) -> Kit {
    let mut k = Kit::neutral(dark);
    let accent = accent(dark);
    k.c.bg_accent = accent;
    k.c.text_accent = accent;
    k.c.border_focus = accent;
    k.c.icon_accent = accent;
    k
}
