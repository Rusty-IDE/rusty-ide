//! How far does a change reach?

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

use super::{
    context::risks,
    graph::{is_test, text},
    text::{count, list, Card},
    uses,
    view::View,
};

const MOST_DIRECT: usize = 30;
const MOST_OTHERS: usize = 15;

/// A name can be passed on through files that import it. Files so many imports away are still connected.
const CONNECTED: usize = 4;

/// From so many common commits on, a file that is missing in the change is named.
const OFTEN: u32 = 3;

const NOT_IN_THIS: &str =
    "uses that are no imports, such as names in settings, texts or requests, or between charts, pipelines and images. Search for those.";

pub fn say(view: &View<'_>, paths: &[String], names: &[String]) -> String {
    let (known, unknown): (Vec<_>, Vec<_>) =
        paths.iter().partition(|path| !view.files(path).is_empty());
    let changed = known.iter().flat_map(|path| view.files(path));
    let changed: BTreeSet<_> = changed.map(|file| &*file.path).collect();
    let mut answers = Vec::new();
    if !changed.is_empty() {
        let what = view.list(known.iter().map(|path| path.as_str()), MOST_OTHERS);
        answers.push(of_change(view, &what, &changed));
        let names: Vec<_> = names.iter().map(|name| name.trim().to_owned()).collect();
        let names: Vec<_> = names.into_iter().filter(|name| !name.is_empty()).collect();
        if !names.is_empty() {
            let connected = view.graph.reached(&changed, CONNECTED);
            answers.extend(uses::say(view, &names, &changed, &connected));
        }
    }
    answers.extend(unknown.into_iter().map(|path| view.no_code(path)));
    answers.join("\n\n")
}

fn of_change<'a>(view: &View<'a>, what: &str, changed: &BTreeSet<&'a str>) -> String {
    let direct = view.graph.reached(changed, 1);
    let all = view.graph.reached(changed, 2);
    let reached = |paths: Vec<&str>, most| match paths.len() {
        0 => "nothing that is known".into(),
        number => format!("{}: {}", count(number, "file"), view.list(paths, most)),
    };
    let code = |path: &&str| !is_test(path);
    let through: Vec<_> = all.difference(&direct).copied().filter(code).collect();
    let direct: Vec<_> = direct.into_iter().filter(code).collect();
    let elsewhere = view
        .is_one_of_several()
        .then_some("uses in other repositories of the project, and ");
    Card::new(format!("A change of {what}"))
        .line("Careful", careful(view, changed))
        .line("Can break directly", reached(direct, MOST_DIRECT))
        .line("Can break through those", reached(through, MOST_OTHERS))
        .line(
            "Routes and commands it reaches",
            list(view.offers(changed.union(&all).copied()), MOST_OTHERS),
        )
        .line(
            "Often changed together with it, but not named by you",
            forgotten(view, changed),
        )
        .line("Tests to run", tests(view, changed))
        .line(
            "Not in this",
            elsewhere.unwrap_or_default().to_owned() + NOT_IN_THIS,
        )
        .finish()
}

/// The changed files that need care, and why.
fn careful(view: &View<'_>, changed: &BTreeSet<&str>) -> String {
    let files = changed.iter().filter_map(|path| {
        let risks = risks(view.file(path)?);
        (!risks.is_empty()).then(|| format!("{} ({})", view.shown(path), risks.join("; ")))
    });
    list(files, MOST_OTHERS)
}

fn tests(view: &View<'_>, changed: &BTreeSet<&str>) -> String {
    let mut tests: BTreeSet<_> = changed
        .iter()
        .flat_map(|path| view.graph.tests_of(path))
        .collect();
    tests.extend(changed.iter().filter(|path| is_test(path)));
    if tests.is_empty() {
        return "none are known for this code".into();
    }
    view.list(tests, MOST_DIRECT)
}

/// Files that usually change in the same commit as these.
fn forgotten<'a>(view: &View<'a>, changed: &BTreeSet<&'a str>) -> String {
    let mut partners = BTreeMap::<&str, u32>::new();
    for pair in changed.iter().flat_map(|path| view.partners(path)) {
        let partner = text(&pair.partner);
        if pair.support >= OFTEN && !changed.contains(partner) {
            let most = partners.entry(partner).or_default();
            *most = pair.support.max(*most);
        }
    }
    let mut partners: Vec<_> = partners.into_iter().collect();
    partners.sort_by_key(|(_, times)| Reverse(*times));
    let partners = partners.into_iter();
    list(
        partners.map(|(partner, times)| format!("{} ({times} times)", view.shown(partner))),
        MOST_OTHERS,
    )
}
