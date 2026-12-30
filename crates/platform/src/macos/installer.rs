//! Replaces the app with a new version.
//!
//! The file is a `.tar.gz` with `Rusty IDE.app` in it. It is unpacked beside the app, and then the two change places in one step.
//! So there is always a whole app, whatever happens in between.

use std::{
    env, fs,
    fs::File,
    path::{Path, PathBuf},
    process::Command,
};

use flate2::read::GzDecoder;
use rustix::fs::{renameat_with, RenameFlags, CWD};
use rusty_app::updates::Installer;
use tar::Archive;

/// See the module.
pub struct ReplaceApp;

impl Installer for ReplaceApp {
    fn system(&self) -> &'static str {
        if cfg!(target_arch = "aarch64") {
            "macos-aarch64"
        } else {
            "macos-x86_64"
        }
    }

    fn install(&self, file: &Path) -> Result<(), String> {
        replace(&this_app()?, file)
    }
}

/// The folder that is the app, such as `/Applications/Rusty IDE.app`.
fn this_app() -> Result<PathBuf, String> {
    let program = env::current_exe().map_err(|why| format!("Rusty does not find itself: {why}"))?;
    // It is in `Contents/MacOS`.
    let app = program.ancestors().nth(3).filter(|app| is_app(app));
    let app = app.ok_or("Only an app can be updated, not a program that cargo made.")?;
    // macOS runs a downloaded app that was never moved from a copy that cannot be changed.
    if app
        .components()
        .any(|part| part.as_os_str() == "AppTranslocation")
    {
        return Err("Put Rusty into the folder Applications first, and start it there.".into());
    }
    Ok(app.into())
}

fn is_app(path: &Path) -> bool {
    path.extension().is_some_and(|kind| kind == "app")
}

fn replace(app: &Path, file: &Path) -> Result<(), String> {
    let beside = app.parent().ok_or("The app is in no folder.")?;
    let not_changed = |why| format!("{} cannot be changed: {why}", beside.display());
    // It is deleted at the end, with the old version in it.
    let folder = tempfile::Builder::new()
        .prefix(".rusty-update-")
        .tempdir_in(beside)
        .map_err(not_changed)?;
    let new = unpack(file, folder.path())?;
    same_maker(app, &new)?;
    renameat_with(CWD, &new, CWD, app, RenameFlags::EXCHANGE).map_err(|why| not_changed(why.into()))
}

/// The app in the archive, unpacked into this folder.
fn unpack(archive: &Path, folder: &Path) -> Result<PathBuf, String> {
    let damaged = |why| format!("The new version cannot be unpacked: {why}");
    let archive = File::open(archive).map_err(damaged)?;
    let mut archive = Archive::new(GzDecoder::new(archive));
    archive.unpack(folder).map_err(damaged)?;
    let mut entries = fs::read_dir(folder).map_err(damaged)?.flatten();
    let app = entries.find(|entry| is_app(&entry.path()));
    let app = app.ok_or("There is no app in the new version.")?;
    Ok(app.path())
}

/// macOS must see the same app in it. Otherwise the user would lose the permissions and be asked for every key again.
fn same_maker(app: &Path, new: &Path) -> Result<(), String> {
    let signed = codesign(&["-d", "-r-"], app)?;
    let rule = signed
        .lines()
        .find_map(|line| line.split_once("designated => "));
    let (_, rule) = rule.ok_or("This Rusty is not signed, so it cannot be updated.")?;
    let rule = format!("-R={rule}");
    codesign(&["--verify", "--strict", &rule], new).map(drop)
}

/// What it prints. It fails when the signature is not as it should be.
fn codesign(arguments: &[&str], app: &Path) -> Result<String, String> {
    let output = Command::new("/usr/bin/codesign")
        .args(arguments)
        .arg(app)
        .output()
        .map_err(|why| format!("The signature cannot be checked: {why}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let why = String::from_utf8_lossy(&output.stderr);
    Err(format!(
        "The signature of the new version is not right: {}",
        why.trim()
    ))
}

#[cfg(test)]
mod tests {
    use flate2::{write::GzEncoder, Compression};
    use tar::Builder;

    use super::*;

    /// An app that only says who it is. Its signature has no certificate, so another text is another maker for macOS.
    fn app(folder: &Path, says: &str) -> PathBuf {
        let app = folder.join("Rusty IDE.app");
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::copy("/usr/bin/true", app.join("Contents/MacOS/rusty")).unwrap();
        let info = format!(
            "<plist version=\"1.0\"><dict><key>CFBundleExecutable</key><string>rusty</string>\
             <key>CFBundleIdentifier</key><string>made.up</string>\
             <key>says</key><string>{says}</string></dict></plist>"
        );
        fs::write(app.join("Contents/Info.plist"), info).unwrap();
        codesign(&["--force", "--sign", "-"], &app).unwrap();
        app
    }

    fn archive(app: &Path, file: &Path) {
        let mut archive = Builder::new(GzEncoder::new(
            File::create(file).unwrap(),
            Compression::fast(),
        ));
        archive.append_dir_all("Rusty IDE.app", app).unwrap();
        archive.into_inner().unwrap().finish().unwrap();
    }

    fn names_in(folder: &Path) -> Vec<String> {
        let entries = fs::read_dir(folder).unwrap().flatten();
        let names = entries.map(|entry| entry.file_name().to_string_lossy().into_owned());
        names.collect()
    }

    #[test]
    fn the_app_is_replaced_only_by_one_of_the_same_maker() {
        let place = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let old = app(place.path(), "old");
        fs::write(place.path().join("Rusty IDE.app/mark"), "").unwrap();
        let file = other.path().join("new.tar.gz");
        let new = app(other.path(), "old");
        archive(&new, &file);
        replace(&old, &file).unwrap();
        assert!(!old.join("mark").exists(), "it is the new one");

        for wrong in ["another maker", "nothing"] {
            if wrong == "nothing" {
                fs::write(&file, wrong).unwrap();
            } else {
                archive(&app(other.path(), wrong), &file);
            }
            replace(&old, &file).unwrap_err();
            codesign(&["--verify", "--strict"], &old).unwrap();
            assert_eq!(names_in(place.path()), ["Rusty IDE.app"]);
        }
    }
}
