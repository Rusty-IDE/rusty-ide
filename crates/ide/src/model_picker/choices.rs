//! What there is to pick, and how it is listed.

use std::collections::BTreeMap;

use gpui_kit::{
    component::searchable_list::{SearchableGroup, SearchableListItem, SearchableVec},
    App, SharedString,
};
use rusty_app::{
    intelligence::only_decides,
    models::{ChosenModel, Offer, PickedModel, Provider, Who},
};

use crate::shared::Shared;

/// The list of the dropdown.
pub type List = SearchableVec<SearchableGroup<Line>>;

/// What the user can pick from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Among {
    #[default]
    Models,
    /// Auto comes first, when it is set up.
    ModelsAndAuto,
}

/// What a line of the list stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Auto,
    Model {
        provider: String,
        name: String,
    },
    /// Shows this provider among the integrations.
    Look(String),
}

impl From<&PickedModel> for Choice {
    fn from(picked: &PickedModel) -> Self {
        match picked {
            PickedModel::Auto => Self::Auto,
            PickedModel::One(model) => Self::Model {
                provider: model.provider.clone(),
                name: model.name.clone(),
            },
        }
    }
}

/// A line of the list.
#[derive(Clone)]
pub struct Line {
    title: SharedString,
    choice: Choice,
}

impl SearchableListItem for Line {
    type Value = Choice;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &Choice {
        &self.choice
    }
}

/// Everything the list is made from.
#[derive(Default, PartialEq)]
pub struct Known {
    has_auto: bool,
    picked: Option<PickedModel>,
    providers: Vec<Provider>,
    accounts: BTreeMap<String, Who>,
    offers: BTreeMap<String, Offer>,
}

impl Known {
    pub fn now(shared: &Shared, among: Among, picked: Option<PickedModel>, cx: &App) -> Self {
        let state = shared.state.read(cx);
        let settings = shared.settings.read(cx);
        let is_ready = settings.intelligence.why_no_auto(state).is_none();
        Self {
            has_auto: among == Among::ModelsAndAuto && is_ready,
            picked,
            providers: shared.app.models.providers(),
            accounts: state.accounts.clone(),
            offers: state.offers.clone(),
        }
    }

    /// What was picked with this line. `None` when it is no model.
    pub fn model(&self, choice: &Choice) -> Option<PickedModel> {
        let (provider, name) = match choice {
            Choice::Auto => return Some(PickedModel::Auto),
            Choice::Look(_) => return None,
            Choice::Model { provider, name } => (provider, name),
        };
        let picked = self.picked.as_ref().and_then(PickedModel::one);
        let offered = match self.offers.get(provider) {
            Some(Offer::Listed(list)) => list.models.iter().find(|model| model.name == *name),
            Some(Offer::Asking | Offer::Problem(_)) | None => None,
        };
        let Some(offered) = offered else {
            // Only the picked one is listed without being offered.
            return self.picked.clone();
        };
        let provider = self.providers.iter().find(|one| one.name == *provider)?;
        Some(ChosenModel::new(provider, offered, picked).into())
    }

    pub fn list(&self) -> List {
        let auto = self.has_auto || self.picked == Some(PickedModel::Auto);
        let auto = auto.then(|| {
            let title = "Auto · the right model for each message".into();
            let line = Line {
                title,
                choice: Choice::Auto,
            };
            SearchableGroup::new("Rusty picks").item(line)
        });
        let models = self.providers.iter().filter_map(|provider| {
            let lines = self.models_of(provider);
            let group = SearchableGroup::new(provider.label.clone());
            (!lines.is_empty()).then(|| group.items(lines))
        });
        let missing: Vec<_> = self
            .providers
            .iter()
            .filter_map(|one| self.look(one))
            .collect();
        let missing = (!missing.is_empty()).then(|| SearchableGroup::new("More").items(missing));
        let groups = auto.into_iter().chain(models).chain(missing);
        SearchableVec::new(groups.collect::<Vec<_>>())
    }

    fn models_of(&self, provider: &Provider) -> Vec<Line> {
        let line = |name: &str, label: &str| Line {
            title: label.to_owned().into(),
            choice: Choice::Model {
                provider: provider.name.clone(),
                name: name.into(),
            },
        };
        let mut lines = Vec::new();
        if let Some(Offer::Listed(list)) = self.offers.get(&provider.name) {
            let models = list.models.iter().filter(|one| !only_decides(&one.name));
            lines.extend(models.map(|model| line(&model.name, &model.label)));
        }
        let picked = self.picked.as_ref().and_then(PickedModel::one);
        let picked = picked.filter(|model| model.provider == provider.name);
        if let Some(model) = picked {
            let shown = line(&model.name, &model.label);
            if lines.iter().all(|line| line.choice != shown.choice) {
                lines.insert(0, shown);
            }
        }
        lines
    }

    /// Why a provider has no models here.
    fn look(&self, provider: &Provider) -> Option<Line> {
        let label = &provider.label;
        let title = match self.offers.get(&provider.name) {
            Some(Offer::Listed(_)) => return None,
            Some(Offer::Asking) => format!("{label}: asking for the models…"),
            Some(Offer::Problem(_)) => format!("{label} did not list its models. See why"),
            None if self.accounts.get(&provider.name) == Some(&Who::Nobody) => {
                format!("Sign in to {label}")
            }
            // Nobody has looked yet.
            None => return None,
        };
        Some(Line {
            title: title.into(),
            choice: Choice::Look(provider.name.clone()),
        })
    }
}
