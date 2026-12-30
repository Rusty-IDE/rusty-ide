use std::{fs, path::Path, path::PathBuf};

use crate::{
    memory::Memory,
    models::{ChosenModel, PickedModel},
    saved::{JsonFile, Saved as _},
    settings::{Settings, Theme},
};

#[test]
fn a_change_is_there_the_next_time_and_told_at_once() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("new/settings.json");
    let (settings, problem) = JsonFile::<Settings>::open(file.clone());
    assert_eq!(problem, None);
    let changes = settings.changes();
    let edit = |settings: &mut Settings| {
        settings.appearance.theme = Theme::Light;
        settings.model = Some(PickedModel::One(ChosenModel {
            provider: "codex".into(),
            name: "m".into(),
            label: "M".into(),
            ..ChosenModel::default()
        }));
    };
    settings.change(Box::new(edit)).unwrap();
    assert!(changes.has_changed().unwrap());
    let (again, _) = JsonFile::<Settings>::open(file);
    assert_eq!(again.now(), settings.now());
    assert_eq!(again.now().appearance.theme, Theme::Light);
}

/// Otherwise an update of the app would lose what the user chose.
#[test]
fn what_a_file_does_not_say_is_as_usual() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("settings.json");
    fs::write(
        &file,
        r#"{ "appearance": { "theme": "dark" }, "older": 1 }"#,
    )
    .unwrap();
    let (settings, problem) = JsonFile::<Settings>::open(file);
    assert_eq!(problem, None);
    let settings = settings.now();
    assert_eq!(settings.appearance.theme, Theme::Dark);
    assert_eq!(settings.startup, Settings::default().startup);
}

#[test]
fn a_damaged_file_is_set_aside_and_told() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("settings.json");
    fs::write(&file, "{ not json").unwrap();
    let (settings, problem) = JsonFile::<Settings>::open(file.clone());
    assert_eq!(settings.now(), Settings::default());
    assert!(problem.unwrap().contains("settings.damaged.json"));
    let edit = |settings: &mut Settings| settings.appearance.text_size = 16.;
    settings.change(Box::new(edit)).unwrap();
    let aside = fs::read_to_string(folder.path().join("settings.damaged.json"));
    assert_eq!(aside.unwrap(), "{ not json");
    assert!(file.is_file());
}

#[test]
fn a_folder_is_listed_once_and_the_list_stays_short() {
    let mut memory = Memory::default();
    for number in 0..20 {
        memory.opened(Path::new(&format!("/{number}")));
    }
    memory.opened(Path::new("/15"));
    assert_eq!(memory.folders.len(), 8);
    assert_eq!(memory.folders[..2], ["/15", "/19"].map(PathBuf::from));
}
