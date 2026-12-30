//! Reads what was published: `update.json`, and beside it `update.json.minisig` with its signature.

use std::collections::BTreeMap;

use minisign_verify::{PublicKey, Signature};
use reqwest::StatusCode;
use serde::Deserialize;

use crate::download::{ask, broke_off, Download};

use super::{Source, Stage, Update, VERSION};

const LIST: &str = "update.json";

/// The newest version.
#[derive(Deserialize)]
struct List {
    version: String,
    /// What is new in it, for the user.
    changes: String,
    /// The file for each system.
    files: BTreeMap<String, File>,
}

#[derive(Deserialize)]
struct File {
    /// Its name. It is in the same folder as the list.
    name: String,
    /// The SHA-512, in Base64.
    checksum: String,
    size: u64,
}

/// The newest version, if it is newer than this one and there is one for this system.
pub async fn newer(source: &Source, system: &str) -> Result<Option<Update>, String> {
    let Some(list) = read(source, LIST).await? else {
        // Nothing was published yet.
        return Ok(None);
    };
    let signature = read(source, &format!("{LIST}.minisig")).await?;
    let signature = signature.unwrap_or_default();
    if !is_ours(&source.key, &list, &signature) {
        return Err("The list of new versions is not signed by Rusty, so it was not used.".into());
    }
    let list: List = serde_json::from_slice(&list)
        .map_err(|why| format!("The list of new versions cannot be read: {why}"))?;
    if numbers(&list.version) <= numbers(VERSION) {
        return Ok(None);
    }
    let mut files = list.files;
    Ok(files.remove(system).map(|file| Update {
        version: list.version,
        changes: list.changes,
        stage: Stage::Offered,
        file: Download {
            address: format!("{}/{}", source.address, file.name),
            checksum: file.checksum,
            size: file.size,
        },
    }))
}

/// `None` when it does not exist.
async fn read(source: &Source, name: &str) -> Result<Option<Vec<u8>>, String> {
    let answer = match ask(&format!("{}/{name}", source.address)).await {
        Err(why) if why.status() == Some(StatusCode::NOT_FOUND) => return Ok(None),
        answer => answer.map_err(|why| broke_off(&why))?,
    };
    let bytes = answer.bytes().await.map_err(|why| broke_off(&why))?;
    Ok(Some(bytes.into()))
}

fn is_ours(key: &str, list: &[u8], signature: &[u8]) -> bool {
    let signature = String::from_utf8_lossy(signature);
    let (Ok(key), Ok(signature)) = (PublicKey::from_base64(key), Signature::decode(&signature))
    else {
        return false;
    };
    key.verify(list, &signature, false).is_ok()
}

/// The parts of a version such as "0.12.3". They are compared one after the other.
fn numbers(version: &str) -> Vec<u64> {
    let parts = version.split('.');
    parts.map(|part| part.parse().unwrap_or(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::numbers;

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(numbers("0.10.0") > numbers("0.9.12"));
        assert!(numbers("1.0.0") > numbers("0.10.0"));
        assert_eq!(numbers("0.2.0"), numbers("0.2.0"));
    }
}
