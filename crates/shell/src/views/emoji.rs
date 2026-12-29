//! The emoji picker: a search and a grid; a click puts the sign where the user was writing.
use crate::state::*;
use crate::ui::*;
use smooth_core::emoji;
use smooth_core::i18n::tr;
use smooth_core::rect;

const PAD: f32 = 18.0;
const TOP: f32 = 44.0;
const CELL: f32 = 46.0;
const COLS: usize = 10;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (COLS as f32 * CELL + PAD * 2.0, (TOP + 6.0 * CELL + PAD * 2.0).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(TOP);
    ui.field(top, Field::Emoji, tr("Search emojis"), Some(g::SEARCH), 15.0);
    a.cut_top(10.0);
    let found = emoji::search(st.draft(Field::Emoji));
    if found.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Emoji));
        return;
    }
    ui.out.body = Some((a, found.len().div_ceil(COLS) as f32 * CELL));
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area();
    for row in emoji::search(st.draft(Field::Emoji)).chunks(COLS) {
        for (e, r) in row.iter().zip(a.cut_top(CELL).columns(COLS, 2.0)) {
            let r = rect(r.x, r.y, r.w, CELL - 4.0);
            ui.spot(r, e.name, 12.0, Act::Emoji(e.ch.to_string()));
            ui.p.text(e.ch, r, Ui::style(24.0, 400, ui.c.text, smooth_compose::Align::Center));
        }
    }
}
