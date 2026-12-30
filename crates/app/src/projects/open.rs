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
    analysis::{Answers, CodeAnalysis},
    changes::CoreChanges,
    chats::{ConnectedCore, CoreChats, User},
    files::FilesOnDisk,
    git::GitProgram,
    library::{Library, Skills, Workflows},
    models::ConnectedModels,
    platform::Platform,
    runs::CoreRuns,
    saved::Saved,
    settings::Settings,
    state::SharedState,
    Threads,
};

use super::{rusty_folder, Parts, Project};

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
    let search_path = platform.search_path();
    let workspace =
        WorkspaceFolder::new(&folder, search_path.clone()).map_err(|e| e.to_string())?;
    let user = Arc::new(User::new(settings));
    let git = GitProgram::new(search_path, models.threads.clone());
    let data = platform.data_folder();
    let answers = Answers {
        code: Arc::new(CodeAnalysis::new(&folder, data.as_deref())),
        git: Arc::new(git),
    };
    let core = core(workspace, models, user.clone(), answers.clone())?;
    let files = FilesOnDisk {
        threads: models.threads.clone(),
        platform,
    };
    let changes = CoreChanges::new(core.clone(), state.clone(), models.threads.clone());
    let runs = CoreRuns::new(core.clone(), models.threads.clone());
    let library = library(&core, &folder, &models.threads);
    let chats = CoreChats::new(
        ConnectedCore::new(core, models.connector()),
        user,
        changes.clone(),
        state,
        models.threads.clone(),
    );
    Ok(Project::new(
        folder,
        Parts {
            chats: Arc::new(chats),
            runs: Arc::new(runs),
            files: Arc::new(files),
            changes: Arc::new(changes),
            library,
            git: answers.git,
            code: answers.code,
        },
    ))
}

/// The core with the chats that are saved in the folder.
fn core(
    workspace: WorkspaceFolder,
    models: &ConnectedModels,
    user: Arc<User>,
    answers: Answers,
) -> Result<Core, String> {
    let folder = answers.code.project();
    let file = folder.join(".rusty/chats/chats.db");
    let database = Database::open(&file, Arc::new(SystemClock)).map_err(|e| e.to_string())?;
    rusty_folder::keep_chats_out_of_git(folder).map_err(|e| e.to_string())?;
    let stores = Stores::from(database);
    let builder = CoreBuilder::new(user, models.keys.clone(), stores, workspace);
    let integrations = models.integrations.iter().cloned();
    let builder = integrations.fold(builder.tools(web_tools(models)), CoreBuilder::integration);
    builder
        .analysis(Arc::new(answers))
        .build()
        .map_err(|e| e.to_string())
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
