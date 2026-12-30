//! The tool that decides, when the user wants it.

use std::sync::Arc;

use async_trait::async_trait;
use rusty_core::{
    deciding::DecisionTools,
    models::Jev,
    protocol::{RunScope, Tool},
    tools::{ToolEnvironment, ToolSource, ToolSourceError},
};

use crate::{
    models::{ConnectedModels, Who},
    saved::Saved,
    settings::Settings,
};

use super::crew::jev;

/// Every run asks again what the user wants, so a change counts from the next message on.
pub struct Decisions {
    pub jev: Arc<Jev>,
    pub models: Arc<ConnectedModels>,
    settings: Arc<dyn Saved<Settings>>,
}

impl Decisions {
    pub fn new(models: Arc<ConnectedModels>, settings: Arc<dyn Saved<Settings>>) -> Self {
        let jev = Jev::new(models.network.clone(), models.keys.clone());
        Self {
            jev: Arc::new(jev),
            models,
            settings,
        }
    }
}

#[async_trait]
impl ToolSource for Decisions {
    async fn tools(
        &self,
        environment: &ToolEnvironment,
        scope: &RunScope,
    ) -> Result<Vec<Arc<dyn Tool>>, ToolSourceError> {
        let wants = self.settings.now().intelligence;
        let Ok(model) = jev(&wants, self.models.as_ref()) else {
            return Ok(Vec::new());
        };
        let key = self.models.keys.who(&model.credential).await;
        // Without a key it could only fail.
        if !wants.decides || !matches!(key, Ok(Who::Somebody | Who::Named(_))) {
            return Ok(Vec::new());
        }
        let tools = DecisionTools {
            decider: self.jev.clone(),
            model,
            sure: wants.sure,
        };
        tools.tools(environment, scope).await
    }
}
