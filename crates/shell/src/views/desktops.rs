//! The virtual desktops: one card per desktop with the windows on it, a way to make a new one
//! and to take one away. Shown only where Windows answers about its desktops at all.
//! The cards scroll when a desktop has more windows than fit.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_platform as os;

const PAD: f32 = 18.0;
pub const CARD_W: f32 = 292.0;
const HEAD: f32 = 30.0;
const ROW: f32 = 34.0;
/// Inside a card: its heading and the rows of its windows.
const CARD_HEAD: f32 = 34.0;
const CARD_PAD: f32 = 8.0;

/// The windows the cards are drawn from: every desktop's, when those are known.
fn source(st: &State) -> &[os::wins::Win] {
    if st.all_wins.is_empty() {
        &st.wins
    } else {
        &st.all_wins
    }
}

fn on<'a>(st: &'a State, d: &smooth_core::desktops::Desktop) -> Vec<&'a os::wins::Win> {
    source(st).iter().filter(|w| st.win_desktop.get(&w.hwnd).is_some_and(|x| d.same(x))).collect()
}

fn rows(st: &State) -> usize {
    st.desktops.iter().map(|d| on(st, d).len()).max().unwrap_or(0).max(1)
}

fn card_h(st: &State) -> f32 {
    CARD_HEAD + rows(st) as f32 * ROW + CARD_PAD
}

pub fn height(st: &State) -> f32 {
    // Padding, heading, the cards, and the note under them.
    PAD * 2.0 + HEAD + 10.0 + card_h(st) + 10.0 + 20.0
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let want = PAD * 2.0 + st.desktops.len().max(1) as f32 * (CARD_W + 12.0) - 12.0;
    (want.min(ctx.w * 0.94).ceil().max(320.0), height(st).min(ctx.h - 90.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD);
    ui.text(tr("Desktops"), head, 17.0, 600, c.text);
    let add = head.cut_right(150.0);
    ui.button(add, Some(g::ADD), tr("New desktop"), Kind::Normal, Act::DesktopCreate);
    a.cut_top(10.0);
    let foot = a.cut_bottom(20.0);
    a.cut_bottom(10.0);
    ui.text(tr("Win+Tab opens this. A window you move stays on that desktop."), foot, 12.0, 400, c.faint);
    // Cards beyond the panel width are at least counted.
    let fit = ((a.w + 12.0) / (CARD_W + 12.0)) as usize;
    if st.desktops.len() > fit {
        ui.right(&format!("+{}", st.desktops.len() - fit), rect(foot.x, foot.y, foot.w - 340.0, foot.h), 12.5, 600, c.dim);
    }
    ui.out.body = Some((a, card_h(st)));
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let a = ui.p.area();
    let mut x = a.x;
    for (n, d) in st.desktops.iter().enumerate() {
        let here = d.same(&st.desktop_now);
        let r = rect(x, a.y, CARD_W, card_h(st));
        x += CARD_W + 12.0;
        if r.right() > a.right() {
            break;
        }
        let dropped_on = st.desktop_drag.as_ref().is_some_and(|(_, over)| over.as_ref().is_some_and(|o| d.same(o)));
        ui.p.fill(
            r,
            16.0,
            if here {
                c.accent.alpha(0.16)
            } else if dropped_on {
                c.accent.alpha(0.28)
            } else {
                c.card
            },
        );
        if dropped_on {
            ui.p.stroke(r, 16.0, 2.5, c.accent);
        } else if here {
            ui.p.stroke(r, 16.0, 1.5, c.accent);
        }
        let label = d.label(n + 1);
        // The whole card goes there; the rows and buttons drawn after it stay on top.
        ui.spot(r, &label, 16.0, Act::DesktopSwitch(d.id.clone()));
        let mut top = r.inset(12.0, 4.0);
        let title = rect(top.x, top.y + 4.0, top.w - 76.0, 22.0);
        ui.spot(title, &label, 14.0, Act::DesktopSwitch(d.id.clone())).role = Role::Radio(here);
        ui.text(&label, title, 14.0, 600, c.text);
        if st.desktops.len() > 1 {
            let gone = rect(top.right() - 30.0, top.y + 2.0, 26.0, 26.0);
            ui.icon_button(gone, g::CLOSE, &format!("{} {}", tr("Remove"), label), Act::DesktopRemove(d.id.clone()));
        }
        if here {
            ui.right(tr("Showing"), rect(top.x, top.y + 4.0, top.w - 36.0, 18.0), 11.5, 400, c.dim);
        }
        top.cut_top(30.0);
        let wins = on(st, d);
        if wins.is_empty() {
            ui.text(tr("Nothing here"), rect(top.x, top.y + 4.0, top.w, 18.0), 12.5, 400, c.faint);
        }
        for w in &wins {
            let mut row = rect(top.x, top.y, top.w, ROW - 6.0);
            let id = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
            let s = ui.spot(row, &w.title, 12.0, Act::Window(w.hwnd));
            s.role = Role::Radio(w.hwnd == st.active);
            ui.picture(&IconRef::App(id), row.cut_left(24.0).center(20.0, 20.0));
            row.cut_left(6.0);
            if !here {
                let mv = row.cut_right(82.0);
                ui.button(mv, None, tr("Move here"), Kind::Quiet, Act::MoveToDesktop(w.hwnd, d.id.clone()));
                row.cut_right(4.0);
            }
            let dragged = st.desktop_drag.as_ref().is_some_and(|(h, _)| *h == w.hwnd);
            ui.text(&w.title, row, 12.5, 400, if dragged { c.faint } else { c.text });
            top.cut_top(ROW);
        }
    }
}
