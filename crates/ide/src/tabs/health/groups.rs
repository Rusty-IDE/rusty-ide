//! Draws the kinds of issues and the folders. A click on one shows its files.

use gpui_kit::{component::v_flex, *};
use rusty_app::analysis::{name_of_kind, FolderHealth, Health, Kind};

use super::{
    parts::{column, draw_dot, draw_line, draw_names, draw_score, quiet, wide},
    HealthTab,
};

const NAME: f32 = 14.;
const HEALTH: f32 = 9.;
const NUMBER: f32 = 5.;

impl HealthTab {
    pub(super) fn draw_issues(health: &Health, cx: &Context<Self>) -> Div {
        let names = draw_names(cx)
            .child(column(NAME).child("Issue"))
            .child(column(NUMBER).child("Found"))
            .child(column(NUMBER).child("Files"))
            .child(wide().child("What it means"));
        let kinds = health.kinds.iter();
        let kinds = kinds.map(|kind| draw_kind(kind, cx).into_any_element());
        draw_list(names, kinds.collect(), "Nothing was found.", cx)
    }

    pub(super) fn draw_folders(health: &Health, cx: &Context<Self>) -> Div {
        let names = draw_names(cx)
            .child(wide().child("Folder"))
            .child(column(HEALTH).child("Health"))
            .child(column(HEALTH).child("Its worst files"))
            .child(column(NUMBER).child("Files"));
        let folders = health.folders.iter();
        let folders = folders.map(|folder| draw_folder(folder, cx).into_any_element());
        draw_list(names, folders.collect(), "There is no code.", cx)
    }
}

/// There are never many of them, so all are drawn.
fn draw_list(names: Div, lines: Vec<AnyElement>, nothing: &'static str, cx: &App) -> Div {
    let nothing = lines.is_empty().then(|| quiet(nothing, cx).p_4().text_sm());
    let lines = div()
        .id("health-groups")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .children(lines);
    v_flex()
        .size_full()
        .child(names)
        .children(nothing)
        .child(lines)
}

fn draw_kind(kind: &Kind, cx: &Context<HealthTab>) -> impl IntoElement + use<> {
    let id = kind.id;
    let name = name_of_kind(id);
    let show = cx.listener(move |tab, _, _, cx| {
        tab.show_only(|filter| filter.kind = Some(id), cx);
    });
    draw_line("issue", &name, cx)
        .child(
            column(NAME)
                .flex()
                .items_center()
                .gap_2()
                .child(draw_dot(kind.worst, cx))
                .child(name.clone()),
        )
        .child(column(NUMBER).child(kind.issues.to_string()))
        .child(column(NUMBER).child(kind.files.to_string()))
        .child(wide().child(quiet(kind.about, cx).truncate()))
        .on_click(show)
}

fn draw_folder(folder: &FolderHealth, cx: &Context<HealthTab>) -> impl IntoElement + use<> {
    let path = folder.path.clone();
    let name = match folder.path.as_str() {
        "." => "Not in a folder".to_owned(),
        path => path.to_owned(),
    };
    let show = cx.listener(move |tab, _, _, cx| {
        tab.show_only(|filter| filter.folder = Some(path.clone()), cx);
    });
    draw_line("folder", &folder.path, cx)
        .child(wide().child(name))
        .child(column(HEALTH).child(draw_score(folder.average, cx)))
        .child(column(HEALTH).child(draw_score(folder.worst_decile, cx)))
        .child(column(NUMBER).child(folder.files.to_string()))
        .on_click(show)
}
