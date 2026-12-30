# Rusty IDE

A desktop app in which an AI agent works on your code. It is written in Rust, its window is drawn with
[GPUI](https://gpui.rs) and [GPUI Kit](https://github.com/longbridge/gpui-kit), and the agent is
[rusty-core](https://github.com/Rusty-IDE/rusty-core).

This is the beginning of a new version. It can open a folder and chat with the agent, which reads and changes files, runs
commands and searches the web. Chats, files and settings are in tabs, beside a panel with the files, the chats and the Git
repositories of the project. All repositories in the folder are found and kept up to date, on every level. Their changes can be
staged, committed, pulled and pushed. You can switch, create, merge, rebase and delete branches, and solve conflicts side by
side. The history shows what each commit changed, and lets you revert it or go back to it. Files can be edited, and there are terminals.
The code of all repositories is analysed in the background, and the Code Health tab shows how good it is, where it is worst, and what helps. It has a map of all files, and shows how the code changed over time. The agent can improve a file for you. Files that say how the project is built and where it runs are part of it: Terraform and Terragrunt, GitHub Actions and other pipelines, Docker, Compose, Kubernetes, Ansible, shell and Make. *Only infrastructure* shows them alone. For work on them, the agent has the skill `infrastructure`: it knows who uses which module, and reads what a Terraform plan would destroy.
It also knows what a change can break, and is sent back once when it leaves code worse than it was or breaks a rule that you wrote in
`.rusty/guidelines`. The Runs tab shows step by step what the agent did, also while it works: what the model received and answered,
every tool with its result and the time it took, who allowed it, and the tokens per day and model. For a change that should be
written down first, the Specs tab holds its spec, design and tasks as Markdown files. The agent writes them with you and builds the
tasks, and nothing of it is in the way of ordinary work. It runs only on macOS so far.

## Run it

You need [Rust](https://rustup.rs) and Xcode. The right version of Rust is installed by itself.

```sh
cargo run
cargo run -- path/to/a/project
```

The first build takes a few minutes. To have Rusty as an app in the Dock, make one and drag it into the folder Applications:

```sh
packaging/macos/make-app.sh
```

It is signed with your certificate for code, if you have one. Then macOS recognises each new build, and does not ask for the keys again.
Run it again for a newer version. The app and `cargo run` have the same chats, settings and keys, but macOS asks once for each key that
the other one saved. Answer "Always Allow".

Then pick a model above the chat. The list has the models of every provider you are signed in to: of Codex or GitHub Copilot, where you
sign in in the browser, or from OpenRouter, OpenAI, Anthropic, Mistral or OpenCode with an API key. The tab "Integrations" shows
all of them, how much of a subscription is used, and adds any other provider: a server such as Ollama, one of your
company, or a service such as Groq or DeepSeek. You enter its address and its API key there.

Each chat keeps its own model. A new one begins with the first model you picked. The title bar shows how much is left of a Codex or Copilot
subscription.

Above the chat you also pick what counts for your next message:

- **The effort**: how hard the model thinks. It is kept with the model of the chat, and is there only when the model lets you choose.
- **The mode.** *Work* changes files. *Plan only* looks, and answers with a plan. *Virtual* writes drafts, which are in no file until
  you keep them.
- **A skill**, which tells the agent how to do one kind of work. The agent also switches by itself.
- **A workflow**, for work that you repeat: a Markdown file with steps. A step ends when its command passes, or when you agree.

Type `/goal` and what should be reached, and the agent works until a reviewer agrees that it is reached. `/investigate` finds out
why something happens. Skills and workflows have tabs of their own, where you open and make them.

*Pause* lets the agent end its current step and then holds it. It reads what you write in the meantime when you press *Resume*.

**The small bar beside *Send*** shows how full the conversation is. Put the mouse on it for the numbers. When it is 80% full, the
agent shortens the older part by itself.

**When the limit of your subscription is reached,** the chat says when it starts again. *Continue then* lets the chat go on by
itself one minute after that. A message or *Cancel* ends the waiting. The chat has to be open, but you can quit Rusty in the
meantime: the chat is opened with its folder, and asks you if the time has passed.

**While you look at another app,** Rusty sends a notification when the agent needs your permission, has a question, or finished or
stopped. A click on it opens the chat. It never says what the agent works on, only the name of the chat. You choose in the settings what you want to hear, and
can try it there. macOS asks you the first time. It shows them only for the app that `make-app.sh` makes, in the folder Applications, and not for `cargo run`.

**When there is a new version,** a line at the top says what is new in it. *Update* downloads it and starts Rusty again. It asks first
if an agent still works. *Later* hides the line until the next start. Rusty looks when it starts and once a day, and you can turn
that off in the settings, or check there yourself. Only published versions do this. There is none yet, and an app that you built
yourself is never replaced.

**Auto mode** lets the agent work without asking you, in every chat. It runs every command, also one that deletes or publishes
something, changes files, and takes the answers that the agent recommends. The chat says what was allowed. Only steps of a
workflow with `ask me` still wait for you. It is off until you turn it on.

`cmd-F` searches in a chat.

Type `@` and a part of a name to put a file or folder into the message. The agent gets its path, and reads what it needs of it.

**Search in all files** with `cmd-shift-F`. It finds files by their name and lines by their text, in all repositories of the
folder. The arrow keys and Enter open what was found, and the results stay beside the file. Switches match the case, whole words or a regular
expression. What Git ignores is not searched.

**A chat inside a file** opens with `cmd-enter`, below the line or the lines you selected. The agent gets these lines, and can do everything it can in
other chats, but only builds: it has no other skills, workflows or goals. It stays there while you work elsewhere, until you close
it with its button. Then it is still in the list of chats.

When the agent is done, the chat says how many files it changed. You can look at the lines, and keep or undo them.

Files save themselves while you type. When the agent or another program changes a file that you are typing in, Rusty asks which
text to keep. New files and folders are made in the panel, and a right click on a file renames or deletes it. Deleted files go to
the Trash.

Two tabs can be beside each other: right click a tab to move it to the other side, or press `cmd-\`. `cmd-alt-\` goes to the
other side.

Terminals are at the bottom: ``ctrl-` `` shows and hides them. `cmd-F` searches in one, `cmd-K` clears it, and a click with `cmd` opens
an address or a place such as `src/main.rs:12`.

## Intelligence

This page of the settings is about small and special models. All of it can stay empty.

- **Auto** picks the model for each message. JEV, a model that only makes decisions, says whether the work is light, standard or heavy,
  and you pick a model for each. It needs an API key for OpenRouter. The chat says which model was picked, and why.
- **Smart tools**: a small model finds what matters in the code, in long files and on web pages, so the large one reads less.
- **Decisions**: the agent can let JEV decide between ways to go on.
- **Secrets Shield** hides keys and passwords from the models.
- **Web search** needs a key for Tavily or Exa.

## MCP servers

MCP servers are outside programs that give the agent more tools, such as the issues of Jira. This tab has those of the open project.

- There are ready forms for GitHub and Atlassian, and one each for any other program and any address.
- Each server shows whether it works and which tools it has. The agent uses them without asking you. In plan mode and in virtual
  mode it gets only those that change nothing, as the server says.
- A switch turns a server off without forgetting it, and servers can be copied from another project.
- Every tool costs some tokens with each message, so turn off what you do not need.

## What is saved, and where

| What | Where |
| --- | --- |
| Chats | `.rusty/chats/chats.db` in the project. A `.gitignore` beside it keeps them out of Git |
| The sign-in of Codex | `codex/auth.json` in the same folder as the settings. A Codex that you installed is not used or changed |
| How good the code was at past commits, once you looked at it | `past` in the same folder as the settings |
| The last analysis of each repository | `analyses` in the same folder as the settings. Nothing is written into the repository |
| The Codex program, if you agreed to download it | `programs` in the same folder as the settings |
| A new version, until it is installed | `update.tar.gz` in the same folder as the settings |
| API keys, also those for searching the web, the variables and headers of MCP servers, and the sign-in of Copilot | The Keychain of macOS, under the name "Rusty IDE keys" |
| What you chose in the settings, and the MCP servers of each project | `~/Library/Application Support/Rusty IDE/settings.json` |
| The last folders, and where the window was | `memory.json` in the same folder |

## The code

[ARCHITECTURE.md](ARCHITECTURE.md) says where things are, and why.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo deny check   # needs `cargo install cargo-deny`
```

To try a change of the core before it is published, point to your copy of it:

```sh
cargo run --config 'patch."https://github.com/Rusty-IDE/rusty-core".rusty-core.path="../rusty-core/crates/core"'
```

To look at the window from a script, build it with `--features driver` and set `GPUI_KIT_DRIVER=stdin`.

## License

MIT or Apache-2.0, as you like.

The icons `files.svg`, `file-plus.svg`, `folder-plus.svg`, `git-branch.svg`, `square-terminal.svg`, `wand-sparkles.svg`,
`list-checks.svg`, `target.svg`, `cloud-download.svg`, `git-merge.svg`, `git-merge-conflict.svg`, `git-commit-horizontal.svg`, `layers.svg`, `minus.svg`, `undo-2.svg`, `trash.svg`, `chart-no-axes-gantt.svg`, `brain.svg`, `plug.svg`, `case-sensitive.svg`, `whole-word.svg`, `regex.svg`, `scroll-text.svg` and `cpu.svg` are from [Lucide](https://lucide.dev), under its [license](crates/ide/assets/LICENSE-LUCIDE).
