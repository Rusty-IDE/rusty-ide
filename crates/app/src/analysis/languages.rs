//! Every language that is analysed, and what belongs to each: its files, its manifests, and how it imports.
//!
//! The parts are in the core, one crate for each language. A new one is added here.

use std::{
    path::Path,
    sync::{Arc, LazyLock},
};

use rusty_guidelines::{GUIDELINES_DIR, RULES_FILE};
use rusty_lang_api::{
    RustImportAdapter, RustImportResolver, TypeScriptImportAdapter, TypeScriptImportResolver,
};
use rusty_repo_model::{
    import_graph::ImportSupport,
    repository_intelligence::{default_manifest_adapters, ignored_directory, ManifestAdapter},
};

use super::infrastructure::is_infrastructure;

/// Those that have no list of their own in the core. Ruby is measured, but nobody understands its imports yet.
const MORE_ENDINGS: [&str; 10] = [
    "rs", "ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "rb",
];

/// How the files of code end, without the dot.
static ENDINGS: LazyLock<Vec<&str>> = LazyLock::new(|| {
    let lists = [
        &MORE_ENDINGS[..],
        rusty_lang_python::SOURCE_EXTENSIONS,
        rusty_lang_go::SOURCE_EXTENSIONS,
        rusty_lang_java::SOURCE_EXTENSIONS,
        rusty_lang_csharp::SOURCE_EXTENSIONS,
        rusty_lang_php::SOURCE_EXTENSIONS,
    ];
    let native = rusty_lang_native::source_extensions();
    lists.concat().into_iter().chain(native).collect()
});

static MANIFESTS: LazyLock<Vec<Arc<dyn ManifestAdapter>>> = LazyLock::new(|| {
    let mut all = default_manifest_adapters();
    all.extend(rusty_lang_python::manifest_adapters());
    all.extend(rusty_lang_go::manifest_adapters());
    all.extend(rusty_lang_java::manifest_adapters());
    all.extend(rusty_lang_csharp::manifest_adapters());
    all.extend(rusty_lang_php::manifest_adapters());
    all.extend(rusty_lang_native::manifest_adapters());
    all
});

pub fn endings() -> Vec<String> {
    ENDINGS.iter().map(|&ending| ending.into()).collect()
}

pub fn manifests() -> Vec<Arc<dyn ManifestAdapter>> {
    MANIFESTS.clone()
}

pub fn imports() -> Vec<ImportSupport> {
    vec![
        ImportSupport {
            adapter: Arc::new(RustImportAdapter),
            resolver: Arc::new(RustImportResolver),
        },
        ImportSupport {
            adapter: Arc::new(TypeScriptImportAdapter),
            resolver: Arc::new(TypeScriptImportResolver),
        },
        rusty_lang_python::import_support(),
        rusty_lang_go::import_support(),
        rusty_lang_java::import_support(),
        rusty_lang_csharp::import_support(),
        rusty_lang_php::import_support(),
        rusty_lang_native::import_support(),
    ]
}

/// Whether this file has the rules of a project. They can change every score.
pub fn are_rules(path: &Path) -> bool {
    path.ends_with(Path::new(GUIDELINES_DIR).join(RULES_FILE))
}

/// Whether the analysis can be different when this changes. The path begins at the folder of the repository.
pub fn matters(path: &Path) -> bool {
    // The chats of Rusty are written all the time.
    if ignored_directory(path).is_some() || path.starts_with(".rusty") {
        return false;
    }
    if is_infrastructure(path) {
        return true;
    }
    let Some(ending) = path.extension().and_then(|ending| ending.to_str()) else {
        // Perhaps a folder that was moved or deleted, with all that is in it.
        return true;
    };
    let name = path.file_name().and_then(|name| name.to_str());
    let decides_imports = |name: &str| {
        let is_config = name.starts_with("tsconfig") || name.starts_with("jsconfig");
        is_config || MANIFESTS.iter().any(|kind| kind.handles(name))
    };
    ENDINGS.contains(&ending) || name.is_some_and(decides_imports)
}
