//! Gets the archive of a program.

use std::{path::Path, time::Duration};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use reqwest::{redirect::Policy, Client, Response};
use sha2::{Digest as _, Sha512};
use tokio::{fs::File, io::AsyncWriteExt as _};

use crate::processes::SignsOfLife;

use super::{not_saved, Program};

/// How long the server may be silent.
const PATIENCE: Duration = Duration::from_secs(30);

const MEGABYTE: u64 = 1_000_000;

/// Saves the archive in this file, and makes sure that it is the right one.
pub async fn to_file(program: &Program, file: &Path, signs: &SignsOfLife) -> Result<(), String> {
    let mut answer = ask(program.address).await.map_err(|why| broke_off(&why))?;
    let mut file = File::create(file).await.map_err(not_saved)?;
    let (mut checksum, mut size, mut told) = (Sha512::new(), 0, None);
    while let Some(piece) = answer.chunk().await.map_err(|why| broke_off(&why))? {
        size += piece.len() as u64;
        if size > program.download_size {
            break;
        }
        checksum.update(&piece);
        file.write_all(&piece).await.map_err(not_saved)?;
        let megabytes = size / MEGABYTE;
        if told.replace(megabytes) != Some(megabytes) {
            let all = program.download_size / MEGABYTE;
            signs.tell(format!("Downloading {megabytes} of {all} MB"));
        }
    }
    file.flush().await.map_err(not_saved)?;
    if size == program.download_size && STANDARD.encode(checksum.finalize()) == program.checksum {
        Ok(())
    } else {
        Err("the download is not the file that was expected, so it was deleted".into())
    }
}

/// Nobody may send us to another place.
async fn ask(address: &str) -> reqwest::Result<Response> {
    let client = Client::builder()
        .connect_timeout(PATIENCE)
        .read_timeout(PATIENCE)
        .redirect(Policy::none())
        .build()?;
    client.get(address).send().await?.error_for_status()
}

fn broke_off(why: &reqwest::Error) -> String {
    format!("the download broke off: {why}")
}
