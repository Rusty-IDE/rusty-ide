# Rusty IDE

A desktop app in which an AI agent works on your code. It is written in Rust, its window is drawn with
[GPUI](https://gpui.rs) and [GPUI Kit](https://github.com/longbridge/gpui-kit), and the agent is
[rusty-core](https://github.com/Rusty-IDE/rusty-core).

This is the beginning of a new version. It can open a folder and chat with the agent, which reads and changes files, runs
commands and searches the web. It has no editor, terminal or settings page yet, and it runs only on macOS so far.

## Run it

You need [Rust](https://rustup.rs) and Xcode. The right version of Rust is installed by itself.

```sh
cargo run
cargo run -- path/to/a/project
```

The first build takes a few minutes. Then pick a model under the text field: from Codex, when you are signed in with the
Codex program, or from OpenRouter, OpenAI, Anthropic, Mistral or OpenCode with an API key.

## What is saved, and where

| What | Where |
| --- | --- |
| Chats | `.rusty/chats/chats.db` in the project. A `.gitignore` beside it keeps them out of Git |
| API keys | The Keychain of macOS, under the name "Rusty IDE keys" |
| The last folders and the model | `~/Library/Application Support/Rusty IDE/settings.json` |

## The code

`src/main.rs` says where things are. The rule behind it: the core decides, and the window shows.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo deny check   # needs `cargo install cargo-deny`
```

To try a change of the core before it is published, point to your copy of it:

```sh
cargo run --config 'patch."https://github.com/Rusty-IDE/rusty-core".rusty-core.path="../rusty-core/crates/core"'
```

To look at the window from a script, build it with `--features driver` and set `GPUI_KIT_DRIVER=stdin`.

## License

MIT or Apache-2.0, as you like.
