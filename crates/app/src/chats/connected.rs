//! The core, with the servers of the user.
//!
//! The core of a project knows only the providers it was made with. The user can describe a server later, or change one. So
//! each is connected when a message goes to it.

use std::{
    collections::BTreeMap,
    ops::Deref,
    sync::{Arc, Mutex, PoisonError},
};

use rusty_core::front_door::Core;

use crate::{
    mcp::ServersOfProject,
    models::{Connector, OwnServer, Provider},
};

/// See the module. Cheap to share.
#[derive(Clone)]
pub struct ConnectedCore {
    core: Core,
    connector: Connector,
    /// The MCP servers of the project.
    pub mcp: ServersOfProject,
    /// The servers as the core knows them.
    known: Arc<Mutex<BTreeMap<String, OwnServer>>>,
}

impl ConnectedCore {
    pub fn new(core: Core, connector: Connector, mcp: ServersOfProject) -> Self {
        Self {
            core,
            mcp,
            connector,
            known: Arc::default(),
        }
    }

    /// Makes sure that the core reaches this provider, as it is described now.
    pub fn connect(&self, provider: &Provider) {
        let Some(server) = &provider.server else {
            return;
        };
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        // The core forgets what it knows about a server that is connected again.
        if known.get(&server.name) != Some(server) {
            self.core.connect(self.connector.connect(server));
            known.insert(server.name.clone(), server.clone());
        }
    }
}

impl Deref for ConnectedCore {
    type Target = Core;

    fn deref(&self) -> &Core {
        &self.core
    }
}
