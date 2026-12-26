use rune::tok::{self, type_};
use rune::{AppSpec, Cx, El, col, row, text};

struct State {
    sidebar: bool,
}

impl Default for State {
    fn default() -> Self {
        Self { sidebar: true }
    }
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = tok::theme(cx.system_dark());
    row()
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(
            col()
                .px(24.0)
                .py(24.0)
                .gap(8.0)
                .child(text("Esploro").font(type_::TITLE).color(t.text))
                .child(text(if s.sidebar { "Sidebar visible" } else { "Sidebar hidden" }).color(t.text)),
        )
}

pub fn start() {
    rune::run(AppSpec::new("Esploro", (1200.0, 780.0), State::default, view));
}
