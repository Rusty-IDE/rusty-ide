//! A program that signs in like the one of Codex.

use std::{
    fs::{self, Permissions},
    os::unix::fs::PermissionsExt as _,
    path::PathBuf,
};

use async_trait::async_trait;

use crate::{
    processes::SignsOfLife,
    programs::{Program, Programs},
};

pub static CODEX: Program = Program {
    name: "codex",
    maker: "Somebody",
    version: "1",
    address: "",
    checksum: "",
    download_size: 2_000_000,
    size: 3_000_000,
    file: "",
};

/// Signs in like Codex, once it was "downloaded" to this file.
pub struct MadeUpProgram(pub PathBuf);

#[async_trait]
impl Programs for MadeUpProgram {
    fn find(&self, _: &Program) -> Option<PathBuf> {
        self.0.is_file().then(|| self.0.clone())
    }

    async fn download(&self, _: &'static Program, _: &SignsOfLife) -> Result<(), String> {
        let script = "#!/bin/sh\n\
            echo 'Starting' >&2\n\
            echo 'https://auth.openai.com/page' >&2\n\
            while [ ! -e \"$CODEX_HOME/go\" ]; do sleep 0.02; done\n\
            grep -q yes \"$CODEX_HOME/go\" || { echo 'you said no' >&2; exit 1; }\n\
            echo \"$@\" > \"$CODEX_HOME/auth.json\"\n";
        fs::write(&self.0, script).unwrap();
        fs::set_permissions(&self.0, Permissions::from_mode(0o755)).unwrap();
        Ok(())
    }
}
