//! The Codex program for macOS. For a newer version, change everything here together. The checksum and the size of the download
//! are at `https://registry.npmjs.org/@openai/codex/<version>`.

use rusty_app::programs::Program;

#[cfg(target_arch = "aarch64")]
pub static CODEX: Program = Program {
    name: "codex",
    maker: "OpenAI",
    version: "0.174.0",
    address: "https://registry.npmjs.org/@openai/codex/-/codex-0.174.0-darwin-arm64.tgz",
    checksum:
        "ie0JZzv1LN9jfbD8qNHYFSFNKdcaupfzHyxlXEyIpmyImAOq3Hf5Gj0FvQybgPIj7whAbypDM7Ym8ykf2AVANA==",
    download_size: 138_086_783,
    size: 279_061_520,
    file: "package/vendor/aarch64-apple-darwin/bin/codex",
};

#[cfg(target_arch = "x86_64")]
pub static CODEX: Program = Program {
    name: "codex",
    maker: "OpenAI",
    version: "0.174.0",
    address: "https://registry.npmjs.org/@openai/codex/-/codex-0.174.0-darwin-x64.tgz",
    checksum:
        "1LyS4j3cZMJ3Hcad2z9nYWw+c/NXBQTlTfbKJJEXtK4scp3ukqBmo8Zy34GGNgm6k83HF9LYBmSxgt+nom6O5g==",
    download_size: 148_885_797,
    size: 300_000_000,
    file: "package/vendor/x86_64-apple-darwin/bin/codex",
};
