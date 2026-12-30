//! Files of the past.

use super::*;

#[tokio::test]
async fn files_are_read_as_they_were() {
    let (_keeps, folder) = empty();
    make(&folder);
    fs::write(folder.join("a.txt"), "two\nlines, no end").unwrap();
    fs::write(folder.join("ä b.txt"), "").unwrap();
    fs::write(folder.join("link"), "a.txt").unwrap();
    git(&folder, "add .");
    let blob = std::process::Command::new("git")
        .current_dir(&folder)
        .args(["rev-parse", ":link"])
        .output()
        .unwrap();
    assert!(blob.status.success());
    let blob = str::from_utf8(&blob.stdout).unwrap().trim();
    git(
        &folder,
        &format!("update-index --cacheinfo 120000,{blob},link"),
    );
    git(&folder, "commit -q -m second");
    let program = GitProgram::new(None, Threads::current());

    let moments = program.moments(&folder).await.unwrap();
    assert_eq!(moments.len(), 2);
    assert!(moments[0].time > 1_600_000_000);
    assert_eq!(moments[0].day.split(' ').count(), 3, "{}", moments[0].day);
    let first = program.files_at(&folder, &moments[0].commit).await.unwrap();
    let second = program.files_at(&folder, &moments[1].commit).await.unwrap();
    let paths: Vec<_> = second.iter().map(|file| (&*file.path, file.size)).collect();
    assert_eq!(paths, [("a.txt", 17), ("ä b.txt", 0)]);

    let names = [&second[0], &second[1], &first[0]].map(|file| &*file.content);
    let contents = program.contents(&folder, &names).await.unwrap();
    let texts: Vec<_> = contents.iter().map(|text| str::from_utf8(text)).collect();
    assert_eq!(texts, [Ok("two\nlines, no end"), Ok(""), Ok("one\n")]);
    let missing = ["0123456789012345678901234567890123456789"];
    assert!(program.contents(&folder, &missing).await.is_err());
}

#[tokio::test]
async fn a_repository_without_commits_has_no_past() {
    let (_keeps, folder) = empty();
    git(&folder, "init -q");
    let program = GitProgram::new(None, Threads::current());
    assert!(program.moments(&folder).await.is_err());
}
