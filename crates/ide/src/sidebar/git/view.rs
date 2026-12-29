//! Draws the Git repository picker.

use std::{cell::RefCell, path::PathBuf, rc::Rc};

use gpui_kit::{
    component::{
        h_flex,
        searchable_list::{SearchableListDelegate, SearchableListItem},
        select::Select,
        v_flex, ActiveTheme as _, Icon, IconName, IndexPath, Sizable as _,
    },
    TestSupportExt as _, *,
};
use rusty_app::git::{Kind, Repository, Standing};

use crate::{shared::name_of, theme};

use super::Repositories;

/// Keeps the search query when fresh repository standings replace the choices.
pub(super) struct RepositoryChoices {
    items: Vec<RepositoryChoice>,
    filter: ChoiceFilter,
}

#[derive(Clone)]
pub(super) struct ChoiceFilter {
    query: Rc<RefCell<String>>,
    matched: Rc<RefCell<Vec<usize>>>,
    paths: Vec<PathBuf>,
}

impl ChoiceFilter {
    pub(super) fn restore(&self) {
        let query = self.query.borrow().trim().to_lowercase();
        *self.matched.borrow_mut() = self
            .paths
            .iter()
            .enumerate()
            .filter(|(_, path)| path.to_string_lossy().to_lowercase().contains(&query))
            .map(|(index, _)| index)
            .collect();
    }
}

impl RepositoryChoices {
    pub(super) fn new(items: Vec<RepositoryChoice>, query: Rc<RefCell<String>>) -> Self {
        let filter = ChoiceFilter {
            query,
            matched: Rc::new(RefCell::new((0..items.len()).collect())),
            paths: items.iter().map(|item| item.0.folder.clone()).collect(),
        };
        Self { items, filter }
    }

    pub(super) fn filter_handle(&self) -> ChoiceFilter {
        self.filter.clone()
    }
}

impl SearchableListDelegate for RepositoryChoices {
    type Item = RepositoryChoice;

    fn items_count(&self, section: usize) -> usize {
        if section == 0 {
            self.filter.matched.borrow().len()
        } else {
            0
        }
    }

    fn item(&self, ix: IndexPath) -> Option<&Self::Item> {
        if ix.section != 0 {
            return None;
        }
        let index = *self.filter.matched.borrow().get(ix.row)?;
        self.items.get(index)
    }

    fn position<V>(&self, value: &V) -> Option<IndexPath>
    where
        Self::Item: SearchableListItem<Value = V>,
        V: PartialEq,
    {
        self.filter
            .matched
            .borrow()
            .iter()
            .position(|&index| self.items[index].value() == value)
            .map(IndexPath::new)
    }

    fn perform_search(&mut self, query: &str, _: &mut Window, _: &mut App) -> Task<()> {
        *self.filter.query.borrow_mut() = query.to_owned();
        self.filter.restore();
        Task::ready(())
    }
}

/// A repository choice is identified by its full path, even when names coincide.
#[derive(Clone)]
pub(super) struct RepositoryChoice(pub Repository);

impl SearchableListItem for RepositoryChoice {
    type Value = std::path::PathBuf;

    fn title(&self) -> SharedString {
        described(&name_of(&self.0.folder), &self.0).into()
    }

    fn display_title(&self) -> Option<AnyElement> {
        Some(
            div()
                .truncate()
                .child(name_of(&self.0.folder))
                .into_any_element(),
        )
    }

    fn value(&self) -> &Self::Value {
        &self.0.folder
    }

    fn matches(&self, query: &str) -> bool {
        self.0
            .folder
            .to_string_lossy()
            .to_lowercase()
            .contains(&query.trim().to_lowercase())
    }

    fn render(&self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let repository = &self.0;
        v_flex()
            .min_w_0()
            .child(draw_name(name_of(&repository.folder), repository, cx))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .truncate()
                    .child(repository.folder.display().to_string()),
            )
            .children(repository.standing.as_ref().map(|how| draw_how(how, cx)))
    }
}

/// The name, and what is to do there.
fn draw_name(name: String, repository: &Repository, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let kind = match repository.kind {
        Kind::Plain => "",
        Kind::Submodule => "submodule",
        Kind::Worktree => "worktree",
    };
    let standing = repository.standing.iter().flatten().next();
    let numbers = standing.map(|standing| {
        let number = |count: usize, before: &str, color| {
            (count > 0).then(|| div().text_color(color).child(format!("{before}{count}")))
        };
        h_flex()
            .flex_none()
            .gap_2()
            .text_xs()
            .children(number(standing.to_pull, "↓", theme.muted_foreground))
            .children(number(standing.to_push, "↑", theme.muted_foreground))
            .children(number(standing.changed, "", theme.primary))
            .children(number(standing.conflicts, "! ", theme.warning))
    });
    h_flex()
        .gap_2()
        .child(div().min_w_0().truncate().child(name))
        .child(
            div()
                .flex_1()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(kind),
        )
        .children(numbers)
}

/// The branch, or why the repository could not be read.
fn draw_how(how: &Result<Standing, String>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (icon, text, color) = match how {
        Ok(standing) => (
            theme::git_icon(),
            standing.head.label().to_owned(),
            theme.muted_foreground,
        ),
        Err(why) => (
            Icon::new(IconName::TriangleAlert),
            why.clone(),
            theme.warning,
        ),
    };
    h_flex()
        .gap_1()
        .text_xs()
        .text_color(color)
        .child(icon.xsmall())
        .child(div().min_w_0().truncate().child(text))
}

/// The same for those who do not see it.
fn described(name: &str, repository: &Repository) -> String {
    match &repository.standing {
        None => name.into(),
        Some(Err(why)) => format!("{name}: {why}"),
        Some(Ok(standing)) => format!(
            "{name}, {}, {} changed, {} conflicts, {} to push, {} to pull",
            standing.head.label(),
            standing.changed,
            standing.conflicts,
            standing.to_push,
            standing.to_pull
        ),
    }
}

impl Render for Repositories {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let all = div()
            .id("repository-picker")
            .test_support()
            .px_2()
            .pb_2()
            .child(
                Select::new(&self.picker)
                    .variable_item_height(true)
                    .menu_max_h(rems(20.))
                    .accessibility_label("Git repository")
                    .accessibility_id("repository-picker")
                    .placeholder("No repositories")
                    .search_placeholder("Find a repository")
                    .empty(|_, _| div().p_2().child("No matching repositories")),
            );
        let work = self.selected(cx).map(|work| {
            div()
                .flex_1()
                .min_h_0()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(work.clone())
        });
        v_flex().size_full().pt_2().child(all).children(work)
    }
}

#[cfg(test)]
mod tests {
    use super::{ChoiceFilter, Rc, RefCell};

    #[test]
    fn filtering_is_case_insensitive_and_survives_replacement() {
        let query = Rc::new(RefCell::new("TOOLS/API".to_owned()));
        let filter = ChoiceFilter {
            query,
            matched: Rc::new(RefCell::new(Vec::new())),
            paths: vec!["/project/apps/api".into(), "/project/tools/api".into()],
        };
        filter.restore();
        assert_eq!(*filter.matched.borrow(), [1]);
        *filter.query.borrow_mut() = "missing".into();
        filter.restore();
        assert!(filter.matched.borrow().is_empty());
        filter.query.borrow_mut().clear();
        filter.restore();
        assert_eq!(*filter.matched.borrow(), [0, 1]);
    }
}
