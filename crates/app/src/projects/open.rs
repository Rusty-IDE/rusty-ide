//! Puts the core together for a folder.

use std::{path::PathBuf, sync::Arc};

use rusty_core::{
    front_door::{CoreBuilder, Stores},
    protocol::SystemClock,
    storage::Database,
    tools::WorkspaceFolder,
    web::{ExaWithoutKey, WebTools},
};

use crate::{
    changes::CoreChanges,
    chats::{CoreChats, User},
    files::FilesOnDisk,
    models::ConnectedModels,
    platform::Platform,
    state::SharedState,
};

use super::{rusty_folder, Project};

/// Opens a folder. The user's shell is asked where programs are, so it can take a moment.
pub fn project(
    folder: PathBuf,
    models: &ConnectedModels,
    platform: Arc<dyn Platform>,
    state: SharedState,
) -> Result<Project, String> {
    if !folder.is_dir() {
        return Err(format!("{} is no folder.", folder.display()));
    }
    let file = folder.join(".rusty/chats/chats.db");
    let database = Database::open(&file, Arc::new(SystemClock)).map_err(|e| e.to_string())?;
    rusty_folder::keep_chats_out_of_git(&folder).map_err(|e| e.to_string())?;
    let search_path = platform.search_path();
    let workspace = WorkspaceFolder::new(&folder, search_path).map_err(|e| e.to_string())?;
    let web = WebTools::new(vec![Arc::new(ExaWithoutKey {
        network: models.network.clone(),
    })]);
    let user = Arc::new(User::default());
    let builder = CoreBuilder::new(
        user.clone(),
        models.keys.clone(),
        Stores::from(database),
        workspace,
    );
    let integrations = models.integrations.iter().cloned();
    let builder = integrations.fold(builder.tools(Arc::new(web)), CoreBuilder::integration);
    let core = builder.build().map_err(|e| e.to_string())?;
    let files = FilesOnDisk {
        threads: models.threads.clone(),
        platform,
    };
    let changes = CoreChanges::new(core.clone(), state, models.threads.clone());
    let chats = CoreChats::new(core, user, changes.clone(), models.threads.clone());
    let project = Project::new(folder, Arc::new(chats), Arc::new(files), Arc::new(changes));
    Ok(project)
}
