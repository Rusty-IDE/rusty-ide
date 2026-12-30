//! Gets a file from the network, and makes sure that it is the right one.

use std::{io, path::Path, time::Duration};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use reqwest::{redirect::Policy, Client, Response};
use sha2::{Digest as _, Sha512};
use tokio::{fs::File, io::AsyncWriteExt as _};

use crate::processes::SignsOfLife;

/// How long the server may be silent.
const PATIENCE: Duration = Duration::from_secs(30);

const MEGABYTE: u64 = 1_000_000;

/// A file that is known before it is downloaded, so it does not matter who sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub address: String,
    /// The SHA-512 of the file, in Base64.
    pub checksum: String,
    /// In bytes.
    pub size: u64,
}

/// Saves it in this file. What is not the right one must not be used.
pub async fn to_file(wanted: &Download, file: &Path, signs: &SignsOfLife) -> Result<(), String> {
    let mut answer = ask(&wanted.address).await.map_err(|why| broke_off(&why))?;
    let mut file = File::create(file).await.map_err(not_saved)?;
    let (mut checksum, mut size, mut told) = (Sha512::new(), 0, None);
    while let Some(piece) = answer.chunk().await.map_err(|why| broke_off(&why))? {
        size += piece.len() as u64;
        if size > wanted.size {
            break;
        }
        checksum.update(&piece);
        file.write_all(&piece).await.map_err(not_saved)?;
        let megabytes = size / MEGABYTE;
        if told.replace(megabytes) != Some(megabytes) {
            let all = wanted.size / MEGABYTE;
            signs.tell(format!("Downloading {megabytes} of {all} MB"));
        }
    }
    file.flush().await.map_err(not_saved)?;
    if size == wanted.size && STANDARD.encode(checksum.finalize()) == wanted.checksum {
        Ok(())
    } else {
        Err("the download is not the file that was expected, so it was deleted".into())
    }
}

/// Asks a server that may send us to another one, as GitHub does.
pub async fn ask(address: &str) -> reqwest::Result<Response> {
    let client = Client::builder()
        .connect_timeout(PATIENCE)
        .read_timeout(PATIENCE)
        .redirect(Policy::limited(5))
        .build()?;
    client.get(address).send().await?.error_for_status()
}

pub fn broke_off(why: &reqwest::Error) -> String {
    format!("the download broke off: {why}")
}

#[expect(clippy::needless_pass_by_value, reason = "it is given to map_err")]
pub fn not_saved(problem: io::Error) -> String {
    format!("the download could not be saved: {problem}")
}
