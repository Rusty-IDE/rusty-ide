//! Puts the core together for a folder.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use rusty_core::{
    front_door::{Core, CoreBuilder, Stores},
    protocol::SystemClock,
    storage::Database,
    tools::WorkspaceFolder,
    web::{ExaWithoutKey, WebTools},
};

use crate::{
    changes::CoreChanges,
    chats::{ConnectedCore, CoreChats, User},
    files::FilesOnDisk,
    library::{Library, Skills, Workflows},
    models::ConnectedModels,
    platform::Platform,
    saved::Saved,
    settings::Settings,
    state::SharedState,
    Threads,
};

use super::{rusty_folder, Project};

/// Opens a folder. The user's shell is asked where programs are, so it can take a moment.
pub fn project(
    folder: PathBuf,
    models: &ConnectedModels,
    platform: Arc<dyn Platform>,
    state: SharedState,
    settings: Arc<dyn Saved<Settings>>,
) -> Result<Project, String> {
    if !folder.is_dir() {
        return Err(format!("{} is no folder.", folder.display()));
    }
    let file = folder.join(".rusty/chats/chats.db");
    let database = Database::open(&file, Arc::new(SystemClock)).map_err(|e| e.to_string())?;
    rusty_folder::keep_chats_out_of_git(&folder).map_err(|e| e.to_string())?;
    let search_path = platform.search_path();
    let workspace = WorkspaceFolder::new(&folder, search_path).map_err(|e| e.to_string())?;
    let user = Arc::new(User::new(settings));
    let builder = CoreBuilder::new(
        user.clone(),
        models.keys.clone(),
        Stores::from(database),
        workspace,
    );
    let integrations = models.integrations.iter().cloned();
    let builder = integrations.fold(builder.tools(web_tools(models)), CoreBuilder::integration);
    let core = builder.build().map_err(|e| e.to_string())?;
    let files = FilesOnDisk {
        threads: models.threads.clone(),
        platform,
    };
    let changes = CoreChanges::new(core.clone(), state, models.threads.clone());
    let library = library(&core, &folder, &models.threads);
    let chats = CoreChats::new(
        ConnectedCore::new(core, models.connector()),
        user,
        changes.clone(),
        models.threads.clone(),
    );
    let project = Project::new(
        folder,
        Arc::new(chats),
        Arc::new(files),
        Arc::new(changes),
        library,
    );
    Ok(project)
}

fn web_tools(models: &ConnectedModels) -> Arc<WebTools> {
    let network = models.network.clone();
    Arc::new(WebTools::new(vec![Arc::new(ExaWithoutKey { network })]))
}

fn library(core: &Core, project: &Path, threads: &Threads) -> Library {
    Library {
        skills: Arc::new(Skills {
            core: core.clone(),
            project: project.into(),
            threads: threads.clone(),
        }),
        workflows: Arc::new(Workflows {
            core: core.clone(),
            project: project.into(),
            threads: threads.clone(),
        }),
    }
}
