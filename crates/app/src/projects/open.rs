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
};

use crate::{
    analysis::{Answers, CodeAnalysis},
    changes::CoreChanges,
    chats::{ConnectedCore, CoreChats, User},
    files::FilesOnDisk,
    git::GitProgram,
    intelligence::Decisions,
    library::{Library, Skills, Workflows},
    mcp::ServersOfProject,
    models::ConnectedModels,
    platform::Platform,
    runs::CoreRuns,
    saved::Saved,
    search::Search,
    settings::Settings,
    specs::Specs,
    state::SharedState,
    web_search, Threads,
};

use super::{rusty_folder, Parts, Project};

/// Opens a folder. The user's shell is asked where programs are, so it can take a moment.
pub fn project(
    folder: PathBuf,
    models: &Arc<ConnectedModels>,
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
    let user = Arc::new(User::new(settings.clone()));
    let decisions = Decisions::new(models.clone(), settings.clone());
    let data = platform.data_folder();
    let answers = Answers {
        code: Arc::new(CodeAnalysis::new(&folder, data.as_deref())),
        git: Arc::new(GitProgram::new(search_path, models.threads.clone())),
    };
    let core = core(workspace, decisions, user.clone(), answers.clone())?;
    let changes = CoreChanges::new(core.clone(), state.clone(), models.threads.clone());
    let mcp = ServersOfProject::new(core.clone(), folder.clone(), settings, models);
    let chats = CoreChats::new(
        ConnectedCore::new(core.clone(), models.connector(), mcp.clone()),
        user,
        changes.clone(),
        state,
        models.threads.clone(),
    );
    let threads = models.threads.clone();
    Ok(Project::new(
        folder.clone(),
        Parts {
            chats: Arc::new(chats),
            changes: Arc::new(changes),
            library: library(&core, &folder, &threads),
            runs: Arc::new(CoreRuns::new(core, threads.clone())),
            search: Search::new(&folder, threads.clone())?,
            specs: Specs::new(answers.git.clone(), threads.clone()),
            files: Arc::new(FilesOnDisk { threads, platform }),
            mcp: Arc::new(mcp),
            git: answers.git,
            code: answers.code,
        },
    ))
}

/// The core with the chats that are saved in the folder.
fn core(
    workspace: WorkspaceFolder,
    decisions: Decisions,
    user: Arc<User>,
    answers: Answers,
) -> Result<Core, String> {
    let folder = answers.code.project();
    let file = folder.join(".rusty/chats/chats.db");
    let database = Database::open(&file, Arc::new(SystemClock)).map_err(|e| e.to_string())?;
    rusty_folder::keep_chats_out_of_git(folder).map_err(|e| e.to_string())?;
    let stores = Stores::from(database);
    let models = decisions.models.clone();
    let builder = CoreBuilder::new(user, models.keys.clone(), stores, workspace);
    let integrations = models.integrations.iter().cloned();
    let builder = integrations.fold(builder, CoreBuilder::integration);
    builder
        .rater(decisions.jev.clone())
        .tools(Arc::new(web_search::tools(&models)))
        .tools(Arc::new(decisions))
        .analysis(Arc::new(answers))
        .build()
        .map_err(|e| e.to_string())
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
