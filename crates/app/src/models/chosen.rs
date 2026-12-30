//! The model that the user picked.

use serde::{Deserialize, Serialize};

use super::{Effort, OfferedModel, Provider};

/// Who answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PickedModel {
    /// Rusty picks one for each message, see [`Intelligence`](crate::intelligence::Intelligence).
    #[serde(with = "auto")]
    Auto,
    /// Always this one.
    One(ChosenModel),
}

/// In a file, Auto is a word in place of a model.
mod auto {
    use serde::{de::Error as _, Deserialize as _, Deserializer, Serializer};

    const WORD: &str = "auto";

    pub fn serialize<S: Serializer>(to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(WORD)
    }

    pub fn deserialize<'a, D: Deserializer<'a>>(from: D) -> Result<(), D::Error> {
        let is_auto = String::deserialize(from)? == WORD;
        is_auto.then_some(()).ok_or(D::Error::custom("no model"))
    }
}

impl PickedModel {
    /// Its name for people.
    pub fn label(&self) -> &str {
        match self {
            Self::Auto => "Auto",
            Self::One(model) => &model.label,
        }
    }

    /// The model, when the user picked one.
    pub fn one(&self) -> Option<&ChosenModel> {
        match self {
            Self::Auto => None,
            Self::One(model) => Some(model),
        }
    }
}

impl From<ChosenModel> for PickedModel {
    fn from(model: ChosenModel) -> Self {
        Self::One(model)
    }
}

/// A model the user picked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChosenModel {
    /// The name of its provider.
    pub provider: String,
    /// Its name with the provider.
    pub name: String,
    /// Its name for people.
    pub label: String,
    /// How hard it can think, from little to much. Empty when that cannot be chosen.
    pub efforts: Vec<Effort>,
    /// How hard it thinks. `None` leaves that to the provider.
    pub effort: Option<Effort>,
}

impl ChosenModel {
    /// It thinks as hard as the model `before`, when it knows how to.
    pub fn new(provider: &Provider, model: &OfferedModel, before: Option<&Self>) -> Self {
        let effort = before.and_then(|before| before.effort);
        Self {
            provider: provider.name.clone(),
            name: model.name.clone(),
            label: model.label.clone(),
            effort: effort.filter(|effort| model.efforts.contains(effort)),
            efforts: model.efforts.clone(),
        }
    }
}
