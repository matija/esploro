use rune::{Color, El, LineCap, Shape, canvas};

#[derive(Clone, Copy)]
pub enum Icon {
    Database,
    Table,
    View,
    Function,
    Sequence,
    Key,
    Column,
    Search,
    Plus,
    Settings,
    Sidebar,
    ChevronRight,
    ChevronLeft,
    ChevronDown,
    X,
    Terminal,
    Layers,
    User,
    Refresh,
    Play,
    Download,
    Plug,
    Pencil,
    Trash,
    Folder,
    Filter,
    Copy,
    Check,
    Grid,
    Moon,
    Sun,
}

fn path(icon: Icon) -> &'static str {
    match icon {
        Icon::Database => {
            "M3 4c0-1.1 2.2-2 5-2s5 .9 5 2-2.2 2-5 2-5-.9-5-2z M3 4v8c0 1.1 2.2 2 5 2s5-.9 5-2V4 M3 8c0 1.1 2.2 2 5 2s5-.9 5-2"
        }
        Icon::Table => "M2.5 3.5h11v9h-11z M2.5 7h11 M6 3.5v9",
        Icon::View => {
            "M2 8s2.5-4 6-4 6 4 6 4-2.5 4-6 4-6-4-6-4z M9.2 8a1.2 1.2 0 1 1-2.4 0 1.2 1.2 0 0 1 2.4 0z"
        }
        Icon::Function => "M5.5 14V4.5A1.5 1.5 0 0 1 7 3h1.5 M4 8h4.5 M10 7.5l3 5 M13 7.5l-3 5",
        Icon::Sequence => {
            "M3 3.5h3.5V7H3z M9.5 3.5H13V7H9.5z M3 9.5h3.5V13H3z M9.5 9.5H13V13H9.5z M6.5 5.25h3 M6.5 11.25h3"
        }
        Icon::Key => {
            "M6.5 8.5a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z M5.8 10.2L13 10.2 M10.5 10.2V12 M12 10.2V11.5"
        }
        Icon::Column => "M3 4h10 M3 8h10 M3 12h6",
        Icon::Search => "M7 12A5 5 0 1 0 7 2a5 5 0 0 0 0 10z M10.8 10.8L14 14",
        Icon::Plus => "M8 3v10 M3 8h10",
        Icon::Sidebar => "M2 3h12v10H2z M6 3v10",
        Icon::Settings => {
            "M6.5 2h3l.4 1.6 1.1.6 1.6-.4 1.5 2.6L13 7.5v1l1.1 1.1-1.5 2.6-1.6-.4-1.1.6L9.5 14h-3l-.4-1.6-1.1-.6-1.6.4-1.5-2.6L3 8.5v-1L1.9 6.4l1.5-2.6 1.6.4 1.1-.6z M10 8a2 2 0 1 1-4 0 2 2 0 1 1 4 0z"
        }
        Icon::ChevronRight => "M6 4l4 4-4 4",
        Icon::ChevronLeft => "M10 4L6 8l4 4",
        Icon::ChevronDown => "M4 6l4 4 4-4",
        Icon::X => "M4 4l8 8 M12 4l-8 8",
        Icon::Terminal => "M3 4l4 4-4 4 M9 12h4",
        Icon::Layers => "M8 2l6 3-6 3-6-3z M2 8l6 3 6-3 M2 11l6 3 6-3",
        Icon::User => {
            "M10.5 5.5a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z M3 14c0-2.5 2.2-4 5-4s5 1.5 5 4"
        }
        Icon::Refresh => "M13 8a5 5 0 1 1-1.46-3.54 M13 3v2.5h-2.5",
        Icon::Play => "M5 3l8 5-8 5z",
        Icon::Download => "M8 2v8 M5 7l3 3 3-3 M3 13h10",
        Icon::Plug => "M6 2v4 M10 2v4 M4 6h8v2a4 4 0 0 1-8 0z M8 12v3",
        Icon::Pencil => "M3 13l1-3 7-7 2 2-7 7z",
        Icon::Trash => "M3 5h10 M6 5V3h4v3 M5 5l1 8h4l1-8",
        Icon::Folder => "M2 4h4l1.5 2H14v7H2z",
        Icon::Filter => "M2 3h12l-4.5 5v4l-3 1V8z",
        Icon::Copy => "M5 5h7v8H5z M3 11V3h7",
        Icon::Check => "M3 8.5l3 3L13 4.5",
        Icon::Grid => "M2.5 2.5h11v11h-11z M2.5 6.2h11 M2.5 9.9h11 M6.2 2.5v11 M9.9 2.5v11",
        Icon::Moon => "M12.5 9.5a4.5 4.5 0 1 1-6-6 4 4 0 0 0 6 6z",
        Icon::Sun => {
            "M10.5 8a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z M8 1.5v1.5 M8 13v1.5 M1.5 8H3 M13 8h1.5 M3.4 3.4l1 1 M11.6 11.6l1 1 M12.6 3.4l-1 1 M4.4 11.6l-1 1"
        }
    }
}

pub fn icon(icon: Icon, size: f32, color: Color, stroke: f32) -> El {
    let shape =
        Shape::new()
            .view_box(16.0, 16.0)
            .stroke_svg(path(icon), stroke, LineCap::Round, color);
    canvas(shape).size(size, size)
}

pub fn icon_el(icon_kind: Icon, size: f32, color: Color) -> El {
    icon(icon_kind, size, color, 1.4)
}
