//! Finds everyone who works on a message.

use rusty_core::{
    protocol::{LevelModels, ModelChoice, ModelName, ModelRef, SecretPolicy},
    recipe::SmartTools,
};

use crate::{
    models::{ChosenModel, Models, PickedModel, Provider},
    settings::Settings,
};

use super::{Intelligence, JEV_PROVIDER};

/// The models that work on a message.
pub struct Crew {
    /// What the user picked.
    pub picked: PickedModel,
    /// Those the core has to reach.
    pub(crate) providers: Vec<Provider>,
    pub(crate) answers: ModelChoice,
    pub(crate) small_model: Option<ModelRef>,
    pub(crate) smart_tools: SmartTools,
    pub(crate) secrets: SecretPolicy,
}

impl Crew {
    /// The error is for the user, such as a level of Auto that has no model.
    pub fn new(
        picked: PickedModel,
        settings: &Settings,
        models: &dyn Models,
    ) -> Result<Self, String> {
        let wants = &settings.intelligence;
        let mut found = Found {
            models,
            providers: Vec::new(),
        };
        let answers = match &picked {
            PickedModel::One(model) => ModelChoice::One(found.reach(model)?),
            PickedModel::Auto => ModelChoice::Auto(Box::new(found.levels(wants)?)),
        };
        // Without it the tools still work, so a provider that is gone is no reason to stop.
        let small_model = wants.small_model.as_ref();
        let small_model = small_model.and_then(|model| found.reach(model).ok());
        Ok(Self {
            picked,
            providers: found.providers,
            answers,
            small_model,
            smart_tools: SmartTools {
                reading: wants.smart_reading,
                searching: wants.smart_search,
            },
            secrets: wants.secrets.into(),
        })
    }
}

struct Found<'a> {
    models: &'a dyn Models,
    providers: Vec<Provider>,
}

impl Found<'_> {
    fn reach(&mut self, model: &ChosenModel) -> Result<ModelRef, String> {
        let provider = self.models.provider(&model.provider)?;
        let reached = ModelRef {
            integration: provider.integration(),
            model: ModelName(model.name.clone()),
            credential: provider.credential(),
            effort: model.effort,
        };
        self.providers.push(provider);
        Ok(reached)
    }

    fn levels(&mut self, wants: &Intelligence) -> Result<LevelModels, String> {
        let mut level = |model: &Option<ChosenModel>, name: &str| match model {
            Some(model) => self.reach(model),
            None => Err(format!(
                "Auto has no model for {name} work. Pick one in the settings, under Intelligence."
            )),
        };
        let levels = &wants.levels;
        let light = level(&levels.light, "light")?;
        let standard = level(&levels.standard, "standard")?;
        let heavy = level(&levels.heavy, "heavy")?;
        Ok(LevelModels {
            light,
            standard,
            heavy,
            rated_by: jev(wants, self.models)?,
        })
    }
}

/// JEV, as the user wants it.
pub(super) fn jev(wants: &Intelligence, models: &dyn Models) -> Result<ModelRef, String> {
    let provider = models.provider(JEV_PROVIDER)?;
    Ok(ModelRef {
        integration: provider.integration(),
        model: ModelName(wants.jev.trim().into()),
        credential: provider.credential(),
        effort: None,
    })
}
