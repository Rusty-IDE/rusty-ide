use std::{fs, os::unix::fs::PermissionsExt as _, time::Duration};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use flate2::{write::GzEncoder, Compression};
use sha2::{Digest as _, Sha512};
use tar::{Builder, Header};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::TcpListener,
};

use super::{Program, Programs as _, ProgramsOnDisk};
use crate::processes::SignsOfLife;

/// An archive with the program and another file.
fn archive() -> Vec<u8> {
    let mut archive = Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    for (name, text) in [("package/other", "no"), ("package/bin/tool", "yes")] {
        let mut header = Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_mode(0o755);
        let added = archive.append_data(&mut header, name, text.as_bytes());
        added.unwrap();
    }
    archive.into_inner().unwrap().finish().unwrap()
}

/// Gives this to everyone who asks, and then says nothing more.
async fn serve(sent: Vec<u8>, promised: usize) -> &'static str {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}/tool", server.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut guest, _)) = server.accept().await {
            let sent = sent.clone();
            tokio::spawn(async move {
                let asked = guest.read(&mut [0; 4096]).await.unwrap();
                assert!(asked > 0);
                let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {promised}\r\n\r\n");
                guest.write_all(head.as_bytes()).await.unwrap();
                guest.write_all(&sent).await.unwrap();
                tokio::time::sleep(Duration::from_secs(60)).await;
            });
        }
    });
    address.leak()
}

fn program(address: &'static str, archive: &[u8]) -> &'static Program {
    let checksum = STANDARD.encode(Sha512::digest(archive));
    Box::leak(Box::new(Program {
        name: "tool",
        maker: "Somebody",
        version: "2",
        address,
        checksum: checksum.leak(),
        download_size: archive.len() as u64,
        size: 3,
        file: "package/bin/tool",
    }))
}

fn names_in(folder: &std::path::Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap();
    let names = entries.map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned());
    names.collect()
}

#[tokio::test]
async fn a_download_replaces_older_versions_and_what_broke_off() {
    let folder = tempfile::tempdir().unwrap();
    let tool = folder.path().join("tool");
    for old in ["1", "unfinished-abc"] {
        fs::create_dir_all(tool.join(old)).unwrap();
    }
    let programs = ProgramsOnDisk(folder.path().into());
    let archive = archive();
    let program = program(serve(archive.clone(), archive.len()).await, &archive);
    assert_eq!(programs.find(program), None);
    let signs = SignsOfLife::default();
    programs.download(program, &signs).await.unwrap();

    let file = programs.find(program).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "yes");
    assert_eq!(
        fs::metadata(file).unwrap().permissions().mode() & 0o777,
        0o755
    );
    assert_eq!(names_in(&tool), ["2"]);
    assert_eq!(names_in(&tool.join("2")), ["tool"]);
}

#[tokio::test]
async fn another_file_than_expected_is_deleted() {
    let folder = tempfile::tempdir().unwrap();
    let programs = ProgramsOnDisk(folder.path().into());
    let expected = archive();
    let mut changed = expected.clone();
    changed[20] ^= 1;
    let longer = [expected.clone(), vec![0]].concat();
    for sent in [changed, longer] {
        let address = serve(sent.clone(), sent.len()).await;
        let program = program(address, &expected);
        let signs = SignsOfLife::default();
        let why = programs.download(program, &signs).await.unwrap_err();
        assert!(why.contains("not the file"), "{why}");
        assert!(names_in(&folder.path().join("tool")).is_empty());
    }
}

#[tokio::test]
async fn a_stopped_download_leaves_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let programs = ProgramsOnDisk(folder.path().into());
    let archive = archive();
    let half = archive[..archive.len() / 2].to_vec();
    let program = program(serve(half, archive.len()).await, &archive);
    let signs = SignsOfLife::default();
    let done = programs.download(program, &signs);
    let stopped = tokio::time::timeout(Duration::from_millis(500), done).await;
    assert!(stopped.is_err());
    assert!(names_in(&folder.path().join("tool")).is_empty());
}
