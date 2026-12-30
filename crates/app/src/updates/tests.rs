use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::TcpListener,
};

use super::{Installer, Source, Stage, Updates};
use crate::{
    processes::{Processes, State},
    saved::JsonFile,
    settings::Settings,
    state::{AppState, SharedState},
    Threads,
};

/// The files in `made_up` are signed with it. Nobody has the secret one any more.
const KEY: &str = "RWTvziJG/Uz4+B9EfVEfFsbBPzrFdSDBc4GeJmbG8nkZIjWykdzJKiZW";
const NEWER: [&[u8]; 2] = [
    include_bytes!("made_up/newer.json"),
    include_bytes!("made_up/newer.json.minisig"),
];
const OLDER: [&[u8]; 2] = [
    include_bytes!("made_up/older.json"),
    include_bytes!("made_up/older.json.minisig"),
];
const APP: &[u8] = b"the new app";

type Published = Arc<Mutex<HashMap<&'static str, Vec<u8>>>>;

/// Gives everyone what is published now.
async fn serve(published: Published) -> String {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", server.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut guest, _)) = server.accept().await {
            let mut asked = [0; 4096];
            let size = guest.read(&mut asked).await.unwrap();
            let asked = String::from_utf8_lossy(&asked[..size]).into_owned();
            let name = asked.split([' ', '/']).nth(2).unwrap();
            let file = published.lock().unwrap().get(name).cloned();
            let status = if file.is_some() { "200 OK" } else { "404 No" };
            let file = file.unwrap_or_default();
            let size = file.len();
            let head =
                format!("HTTP/1.1 {status}\r\nconnection: close\r\ncontent-length: {size}\r\n\r\n");
            guest
                .write_all(&[head.as_bytes(), &file].concat())
                .await
                .unwrap();
        }
    });
    address
}

/// Keeps what it should install.
#[derive(Default)]
struct Shelf(Mutex<Vec<u8>>);

impl Installer for Shelf {
    fn system(&self) -> &'static str {
        "made-up"
    }

    fn install(&self, file: &Path) -> Result<(), String> {
        *self.0.lock().unwrap() = std::fs::read(file).unwrap();
        Ok(())
    }
}

struct Desk {
    updates: Updates,
    shelf: Arc<Shelf>,
    published: Published,
    _folder: tempfile::TempDir,
}

async fn desk([list, signature]: [&[u8]; 2]) -> Desk {
    let published = Published::default();
    published.lock().unwrap().extend([
        ("update.json", list.to_vec()),
        ("update.json.minisig", signature.to_vec()),
        ("app.tar.gz", APP.to_vec()),
    ]);
    let source = Source {
        address: serve(published.clone()).await,
        key: KEY.into(),
    };
    let (folder, shelf) = (tempfile::tempdir().unwrap(), Arc::new(Shelf::default()));
    let settings = JsonFile::<Settings>::open(folder.path().join("settings.json")).0;
    let updates = Updates {
        source: Some(source),
        installer: shelf.clone(),
        settings: Arc::new(settings),
        state: SharedState::default(),
        processes: Processes::new(Threads::current()),
        threads: Threads::current(),
        file: folder.path().join("updates/new"),
    };
    Desk {
        updates,
        shelf,
        published,
        _folder: folder,
    }
}

impl Desk {
    fn stage(&self) -> Option<Stage> {
        self.updates.state.now().update.map(|update| update.stage)
    }

    async fn until(&self, is_so: impl FnMut(&AppState) -> bool) {
        let mut state = self.updates.state.changes();
        let wait = tokio::time::timeout(Duration::from_secs(20), state.wait_for(is_so));
        drop(wait.await.unwrap());
    }
}

#[tokio::test]
async fn a_newer_version_is_offered_downloaded_and_installed() {
    let desk = desk(NEWER).await;
    assert_eq!(desk.updates.look().await, Ok(true));
    let update = desk.updates.state.now().update.unwrap();
    assert_eq!(
        (&*update.version, &*update.changes),
        ("99.0.0", "It is faster.")
    );
    assert_eq!(update.stage, Stage::Offered);

    desk.updates.get();
    desk.until(|state| state.restart_to_update).await;
    assert_eq!(desk.stage(), Some(Stage::Ready));
    // The next look does not forget that.
    assert_eq!(desk.updates.look().await, Ok(true));
    assert_eq!(desk.stage(), Some(Stage::Ready));
    desk.updates.install().await.unwrap();
    assert_eq!(*desk.shelf.0.lock().unwrap(), APP);
    assert!(!desk.updates.file.exists());
}

#[tokio::test]
async fn nothing_is_offered_when_there_is_nothing_newer() {
    let desk = desk(OLDER).await;
    assert_eq!(desk.updates.look().await, Ok(false));
    desk.published.lock().unwrap().clear();
    assert_eq!(desk.updates.look().await, Ok(false));
    assert_eq!(desk.stage(), None);
    let at_home = Updates {
        source: None,
        ..desk.updates.clone()
    };
    assert!(at_home.look().await.unwrap_err().contains("built at home"));
}

#[tokio::test]
async fn a_list_that_is_not_signed_by_us_is_not_believed() {
    let changed = String::from_utf8_lossy(NEWER[0]).replace("faster", "slower");
    for wrong in [
        [NEWER[0], OLDER[1]],
        [changed.as_bytes(), NEWER[1]],
        [NEWER[0], b"nonsense"],
    ] {
        let desk = desk(wrong).await;
        let why = desk.updates.look().await.unwrap_err();
        assert!(why.contains("not signed"), "{why}");
        assert_eq!(desk.stage(), None);
    }
}

#[tokio::test]
async fn a_damaged_download_is_not_installed_and_can_be_tried_again() {
    let desk = desk(NEWER).await;
    desk.updates.look().await.unwrap();
    let publish = |file: &[u8]| {
        let mut published = desk.published.lock().unwrap();
        published.insert("app.tar.gz", file.to_vec());
    };
    publish(b"another app");
    desk.updates.get();
    let mut shown = desk.updates.processes.shown();
    let failed = shown.wait_for(|all| all.iter().any(|one| matches!(one.state, State::Failed(_))));
    drop(failed.await.unwrap());
    assert_eq!(desk.stage(), Some(Stage::Offered));
    assert!(!desk.updates.state.now().restart_to_update);
    publish(APP);
    desk.updates.get();
    desk.until(|state| state.restart_to_update).await;
}
