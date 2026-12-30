# How Rusty IDE is built

Read this first. It says where things belong, and why. Each folder explains itself at the top of its first file.

## Three crates

```text
crates/ide        The window. Shows things and passes on what the user does. Knows GPUI.
    │
    ├──▶ crates/platform   What differs between macOS, Linux and Windows.
    ▼         │
crates/app ◀──┘   What Rusty can do: chats, models, projects, files, terminals, settings, processes.
    │             Knows neither windows nor the system it runs on.
    ▼
rusty-core        The agent, and the parts that read, measure and score code. A project of its own.
```

The arrows are dependencies, and Cargo enforces them: `app` cannot draw because it does not have GPUI, and `ide` cannot
reach the core because it does not have it either.

| Question | Answer |
| --- | --- |
| Does it decide something, or remember it? | `app` |
| Is it done differently on another system? | An interface in `app/src/platform.rs`, and its behaviour in `platform` |
| Is it about how something looks, or where a click goes? | `ide` |
| Is it a rule about what the agent may do? | Not here. That belongs to the core |

## Interfaces and behaviours

The window only sees interfaces, so it can be tested with made-up ones, and a behaviour can be replaced without touching it.

| Interface | What for | Behaviour today |
| --- | --- | --- |
| `Projects` | Opening a folder | `OpenedProjects` |
| `Chats` | The chats of a project, and the agent at work | `CoreChats`, with the core |
| `Models` | Providers and their models | `ConnectedModels`, with the core |
| `Changes` | Keeping and undoing what the agent changed in a chat, and its drafts | `CoreChanges`, with the core |
| `McpServers` | The MCP servers of a project: adding, asking, copying and removing them | `ServersOfProject`, with the core |
| `Shelf` | Listing, making and copying files of one kind that the agent works with | `Skills` and `Workflows`, with the core |
| `Account` | Who is signed in to a provider, and signing in and out | `KeyAccount`, `CopilotAccount`, `CodexAccount`, and `NoAccount` for a server that asks nobody |
| `Saved<Settings>`, `Saved<Memory>` | What the user chose, and what the app remembers | `JsonFile` |
| `Programs` | Programs of others, downloaded when the user agrees | `ProgramsOnDisk` |
| `Files` | The files of a project on the disk: looking, saving, making, renaming and deleting | `FilesOnDisk` |
| `Watcher` | Hearing which files change, whoever does it | `SystemWatcher` |
| `Git` | Looking at a repository, showing the lines of a file, its branches, commits and conflicts, and doing what the user wants (`Order`) | `GitProgram`, the Git that the user has installed |
| `Terminals` | Starting a shell, typing in it, and what to show of it. It has one behaviour, and a real shell is quick enough for tests, so it is no trait | `Terminals`, with `alacritty_terminal` |
| `Process` | Work in the background | The processes in `startup.rs`, `FindRepositories`, `FollowRepositories`, `WatchFiles`, `ReadLibrary`, `FollowCode`, `AnalyseCode`, `FollowUsage`, `LookForUpdates`, `GetUpdate`, and `SignInOnPage` |
| `Mountable` | What a tab and a panel have in common, in the crate `ide` | See the next two |
| `Tab` | Something that is shown in a tab, in the crate `ide` | Chat, changes, difference, file, terminal, Code Health, runs, integrations, MCP servers, specs, skills, workflows, settings and projects |
| `Panel` | Something that is shown in the sidebar, in the crate `ide` | Files, chats, Git and search |
| `Notifier` | Showing a notification, and hearing the click on it | `NotificationCenter`, in the crate `platform` |
| `Installer` | Putting a new version in the place of the app | `ReplaceApp`, in the crate `platform` |
| `Platform`, `KeyStore` | What differs per system | `macos` in the crate `platform` |

Things that can be grouped share one interface, and what uses them is built on that interface alone. So a new tab, panel,
process or provider is added beside the others, and nothing else changes. Before writing a second thing of a kind, look for
what it has in common with the first.

A few patterns come back everywhere, and are worth knowing:

| Pattern | Where |
| --- | --- |
| Strategy: one interface, behaviours to choose from | `Platform`, `KeyStore`, `Account` |
| Command: work as a thing that can be started, stopped and run again | `Process`, `Order` for Git, and `Action` of a tab or panel |
| Observer: whoever shows something follows it, and is not told what to do | `changes()` in `app`, `follow` in `ide/src/shared.rs` |
| Factory: one place makes the things, the rest knows the interface | `RustyApp::start`, `ide/src/window/make.rs` |

A feature has one interface, for those who use it from outside. The parts inside a feature have none, because nobody else can
see them. An interface inside is added when a second behaviour exists, or when a test needs a made-up one.

`crates/app/src/lib.rs` is the only place that picks the behaviours.

## Settings, memory and state

- **Settings** are what the user chose. They are in one file, `settings.json`, with a section per feature. A new option is a
  field with a default in `app/src/settings.rs`, and a line on the settings page.
- **Memory** is what the app noticed by itself: the last folders, where the window was, and which chats wait for a limit. It is in `memory.json`, so that
  nobody has to look through it to find an option.
- **Keys** are only in the key store of the system.
- **State** is what is selected or known now, such as the Git repository to work with, who is signed in, and
  which changes of the agent are open. It is in `app/src/state.rs` and not saved.

Any part of the window may change these, and any part may follow them. That is how parts influence each other without knowing
each other: the Git panel selects a repository, and the title bar shows it. What only one tab or panel needs stays in it.

Every change of settings and memory goes through `Saved::change`, which saves it and tells everyone who shows it. A damaged
file is set aside and the user is told. It is never overwritten.

A project cannot have settings of its own yet. That is added with the first option that needs it.

## Work in the background

Everything that goes on by itself is a `Process`: a check at startup, looking for Git repositories, and the analysis of the
code. Nobody starts background work any other way, so the user sees all of it in the bar at the bottom, and
can stop it or run it again there.

`Processes` looks after them. A process says how long it may be silent, and tells how far it is while it works. One that is
silent for longer is ended. One that fails or breaks shows why above the tabs, with a button to try again. There is one process
of each name: starting it again replaces the one before.

A process without `patience` only waits for something to happen, as long as the app runs. It is shown as waiting, and not as
work.

When the app quits, all work is ended first, together with the programs it started.

A run of the agent is no process. It belongs to its chat, which shows and stops it. A terminal is none either. It belongs to
its tab.

## Startup

What the window cannot do without comes first: the settings, the threads and the network. This takes no noticeable time and
does not wait for anyone.

Then the window opens, and the processes in `startup.rs` run while the user can already work: the last project is opened, the
key store is tried, and every provider with an account is asked for its list of models, which costs nothing. `FollowUsage` asks every few minutes
how much of the subscriptions is left. They run at the same time and do not know each other. A new check is a new `Process` there.

Opening a project starts six more processes. `FindRepositories` looks for the Git repositories in it, and `FollowRepositories`
keeps all of them up to date. `WatchFiles` notices when its files change.
`ReadLibrary` keeps the lists of skills and workflows as the files are. `FollowCode` notices when a repository has to be analysed,
and `AnalyseCode` does that.

## The window

The window has two places in which things are mounted, and each place knows only an interface:

```text
crates/ide/src
  window/            the frame: rail, title, bar at the bottom. `make.rs` makes the tabs, `open.rs` opens them
                     `bottom.rs` = the place of the terminals, below the others
  tabs/              tab.rs = what a tab is     space/ = where they are open     sides/ = two of these
    changes/  chat/  difference/  file/  health/  integrations/  library/  mcp/  projects/  runs/  settings/  specs/  terminal/
  mountable.rs       what a tab and a panel have in common
  lines.rs           shows changed lines, for the tabs that have some
  model_picker/      the list of models, for a chat and for the settings
  rows.rs            the lines of a list with columns, in every tab the same
  sidebar/           panel.rs = what a panel is     mod.rs = where one is shown
    files/  chats/  git/  search/
```

Each tab and each panel has a folder of its own, always with the same files: `mod.rs` has the state and the logic, `tab.rs` or
`panel.rs` fills in the interface, and `view.rs` draws. A bigger one has more files for its parts.

A panel opens nothing itself. It says what the user wants, and the window opens it.

`Mountable` is what each tab and each panel fills in:

| Part | What for |
| --- | --- |
| `title`, `icon` | How it is called |
| `actions` | What only this kind can do. A tab has them in its menu, and a panel in the line above it |
| `mount`, `unmount` | It was put in its place, and is taken away |

`Tab` adds what is only true for tabs. `What` says what a tab shows, and opening the same thing again goes to the tab it has:

| Part | What for |
| --- | --- |
| `features` | Whether it can be closed, and whether there may be a second one |
| `state` | Quiet, working, or waiting for the user. It colours the icon |
| `loses` | What is lost when it is closed. The user is asked first |
| `shown` | It came to the front |

`Panel` adds a `name` for the rail, and `read_again` for when the agent may have changed something.

What is in the background is not drawn, but keeps its state and goes on working. A new tab is a folder, a value of `What`, and
a line in `window/make.rs`. A new panel is a folder and a line in `window/open.rs`.

There are two places for tabs: the large one, and the one at the bottom for terminals. `window/open.rs` decides where a tab
goes. The one at the bottom is a `Tabs`. The large one is `Sides`, which has two of them, left and right, and shows only those
in which something is open:

- The side the user clicked last is the one in use, with a line above it. What is opened goes there, or to the tab that has it
  already, on any side.
- The changes of a chat open on the side opposite the chat, so both are visible.
- A tab that is moved is not closed. `Tabs::take` and `Tabs::put` hand it over, and it does not notice. So a chat goes on.

## What a message asks for

A message has a text, and a `Wish`: the mode, and a skill, workflow or goal to begin or give up. The pickers above the chat and
the commands after a `/` only change the wish of the next message. When the message is sent, the wish comes true and is empty
again. Only the mode stays, and the chat is opened in it the next time.

`Wish::why_not` has every reason why something does not fit, and the window and the sending ask the same one. So a mode that is
not possible is grey, and a message that does not fit is not sent and stays in the field.

`Work` is what the chat works on: the open skill, the tasks, the steps of the workflow, and the goal. The core saves it, and the
chat reads it again when something in it changed. The plan above the message field draws it, and decides nothing.

A step that has neither a command that proves it nor a question for the user is shown as not proven.

## Which model answers

`Offers` asks the providers for their models and puts them into the shared state. Every list of models (`ide/src/model_picker`) shows that and asks nobody itself.

A chat has a `PickedModel`: one model, or Auto. `Conversation::model` gives the one of the chat, or the usual one of the settings when
the chat has none or its own is gone. The core saves it with the chat.

`Crew` in `app/src/intelligence` turns the settings into who works on a message: the model that answers, or one for each level of
work with JEV to pick between them, and the small model for smart tools. It is the only place that knows how these belong together.
`Decisions` gives the agent the tool with which JEV decides, and looks at the settings at the start of each run. `web_search.rs` has the services that search the web.

## A chat inside a file

It is the same `Chat` as in a tab. What is different is that it has a `Spot`: the file, the lines and their text. A message takes it along
as a second part, which the agent reads and the chat does not show. A message with a spot cannot change the skill.

The editor cannot hold another view between its lines. `tabs/file/inline_chat` lets it leave rows blank and draws the chat over
them. A mark of the editor follows the lines while the text changes. The shared state says which chats are in a file, so the list of
chats leads there and does not open them twice.

## Steering a run

`Chats::steer` stops, pauses and resumes. The core ends the current step before it holds, so a long command or a helper agent
ends first. `Conversation::pace` tells the window what to show. A run needs a moment to start, and what the user wants until
then is kept and done as soon as the run is there.

## The limit of a provider

The core ends such a run as `UsedUp`, with the time when the limit starts again. When the provider names none, `CoreChats` asks its
quota. `chats/limit.rs` does the rest: it tells the user, waits, and says "Continue." The time is looked at every 20 seconds, because
counting stands still while the computer sleeps. A wait is in `memory.json`, and `open_waiting` opens its chat with the project.

## Notifications

`Conversation` hears everything that happens in a chat. `chats/worth_telling.rs` picks what the user wants to hear about, and
`notifications.rs` decides with the settings and `is_in_front` whether to show it. A click sets `show_chat` in the state, and the window goes
there. When the user comes back in another way, the notification is taken away.

A notification can be read on a locked screen. So it has only the name of the chat, and nothing can be allowed in it.

macOS wants a signed app in a normal folder. It refuses one in a temporary folder, as if it did not exist, so a trial has to be somewhere else.

## Auto mode

The core asks the app whether something may be done, and `User` either shows it or lets Auto mode answer. What Auto mode may
answer is only in `chats/auto_mode.rs`. It allows everything once, also what deletes or publishes, and never the step of a
workflow with `ask me`. The core refuses that as well. Turning it on answers what already waits, and turning it off counts from
the next question on. The agent is told that the user has not seen a question.

## Skills and workflows

Both are Markdown files, in `.rusty/skills` and `.rusty/workflows` of the project. There is no form for them: the page lists
them, and a file is edited like any other. Those that come with Rusty can be copied into the project, and then the copy counts.
A file that cannot be used is shown with the reason. One page, `tabs/library`, shows either `Shelf`.

## Integrations

`models/providers.rs` has the providers that Rusty knows, and what the user should know about each. The user can add
more: a server at home, one of a company, or any service that speaks like OpenAI or Anthropic. Each is one more `Provider`,
described by an `OwnServer` in the settings. `server_kinds.rs` only fills in the form with what is usual for some. Its name never
changes, because its key and its chats belong to it. The key and the values of extra headers are in the key store. The settings
have only the names of the headers. The core of an open project does not know a provider that is added later, so `ConnectedCore`
connects it when a message goes to it.

`tabs/integrations` shows all of them, and is the one place to sign in. The list of models of a chat leads there.

## MCP servers

`app/src/mcp` has the servers of a project, and `tabs/mcp` shows them. Every way to set one up is a `Form`: some questions, and a
function that says what the answers mean. The window draws all forms in the same way and knows none of them, so a new one is a file
in `mcp/forms` and a line in `FORMS`.

- **Each project has its own servers,** because each works with other accounts. They are in the settings, by folder, and not in the
  project, so that nobody commits them.
- **All variables and headers are in the key store,** because nobody can tell which ones are secret. The settings have their names.
  Forms often put several answers into one secret, so to change a server the user enters the token once more.
- **The core connects them.** What the page shows comes from the connection that the next message uses. `CoreChats` gives each run
  the servers that are on.
- **A server that is off or removed ends** as soon as no run uses it.

## Accounts

Every provider has an `Account`, in `app/src/models/accounts`. What differs is its `Way`:

| Way | Provider | Where the secret is |
| --- | --- | --- |
| `Key`: the user enters an API key | OpenRouter, OpenAI and the others | The key store of the system |
| `Browser`: the user signs in on a page, with a code from Rusty | GitHub Copilot | The key store of the system |
| `Browser`: the same, but the Codex program does it | Codex | A file of Rusty, `codex/auth.json` beside the settings |
| `Open`: nobody is asked | A server of the user that wants no key | There is none |

The window draws what the way needs, and does not ask which provider it is. It goes through `Accounts`, which also tells the
shared state. A sign-in on a page is a process, so it goes on when the dialog is closed, and can be stopped in the bar at the
bottom.

The core signs in to Copilot and renews all tokens. No provider needs an SDK to answer.

**Nothing has to be installed for a provider.** Rusty never looks for a Codex or Copilot of the user, and does not touch their
files. So it works the same for everyone, and signing out of Rusty leaves the other programs signed in.

## New versions

`Updates` in `updates/mod.rs` reads `update.json` where the versions are published, and puts a newer one into the state. The window
shows it (`window/update.rs`). Only *Update* starts the download, and then `leave` asks as it does for quitting before Rusty starts again.

```json
{"version": "0.3.0", "changes": "What is new, for the user.",
 "files": {"macos-aarch64": {"name": "Rusty-IDE-0.3.0-macos-aarch64.tar.gz", "checksum": "SHA-512 in Base64", "size": 37907586}}}
```

- The file is beside `update.json`, and so is the signature `update.json.minisig`, made with [minisign](https://jedisct1.github.io/minisign/).
  Nothing in the list is used before the signature is right. Everything else follows from it: the version, the size and the checksum.
- On a Mac, `installer.rs` also wants an app with the same identifier and certificate. It unpacks beside the app, and the two change
  places in one step. So the old version stays whole until the new one is there, and also when anything fails.
- Two variables of the build decide about it. `RUSTY_UPDATE_KEY` is the public key. Without it, as in a build at home, Rusty never
  looks. `RUSTY_UPDATE_ADDRESS` is another place, for trying it with made-up versions.
- The secret key must not be lost or seen by anyone. Without it no Rusty accepts another version, and who has it can publish one.

## Programs that are downloaded

Only signing in to Codex needs a program of its maker. `InBrowser::needs` says so, and the window asks the user before
`download_and_sign_in`. Rusty never downloads a program unasked.

A `Program` has a fixed version, size and checksum, so everyone gets the file that we tried. It is different for each system,
so it comes from `Platform`. `Programs` puts it in `~/Library/Application Support/Rusty IDE/programs`, and deletes older
versions. For a newer Codex, change `platform/src/macos/codex.rs`.

## Editing files

There is no button to save. `Documents` has the open files, and saves what the user types: half a second after the last key,
and at once when the editor loses the focus, the tab is closed, or the app quits. `cmd-S` saves at once, too.

One `Worker` for each file does all of it, one thing after the other. Two tabs with the same file share it. The window only
shows its `State`, and has no rules of its own.

**Rusty never overwrites what someone else wrote.** A save names the text that the user knows. When the disk holds another one,
nothing is written:

| Someone else changed the file, and the user | What happens |
| --- | --- |
| typed nothing since the last save | The editor shows the new text. The cursor stays where it is, and the change can be undone |
| typed something | Saving stops, and the user decides: keep mine, or take the other one |

- A file is replaced in one step, and keeps its permissions and line ends. A link stays a link.
- Text that is not UTF-8, and protected files, are only shown. Files over 4 MB and files that are not text are not opened.
- `WatchFiles` tells the open files and the tree what changed. The tree then reads only the folders that are shown.
- Before a file or folder is renamed or deleted, its open files are saved. When that is not possible, nothing is done.
- Quitting and opening another folder ask first when something would be lost. Both go through `window/leave.rs`.

## Search

`app/src/search` finds names and lines for the panel `sidebar/search`, and the files that a message names with an `@`
(`tabs/chat/mention.rs`). `Search` is no trait, because it has one behaviour and is quick enough for tests.

- **It is the search of the agent.** `DiskFiles` of the core walks the folder, so the user and the agent see the same files. The
  switches become a regular expression, because that is what the core understands.
- **There is no index.** The disk is read each time, so nothing can be out of date. 25,000 files take about two seconds, and a
  new letter ends the search before it.
- **An `@` sends a path, not a file.** The agent reads the parts it needs, with the tools that keep an answer small. A sentence
  beside the message tells it what the `@` means. The user does not see it.

## Git

A project is a folder with any number of repositories, on every level. `app/src/git` finds all of them, and the panel shows each
with its branch, its changed files and conflicts, and the commits to push and to pull. Selecting one only says which one the user
works with.

- Repositories can be inside each other, and ignored by the one around them. Submodules count, and so do worktrees and a
  repository around the folder, even though they are outside. Folders with downloads (`node_modules`), build results (`target`)
  and hidden folders are not searched.
- **Every repository is followed, not only the selected one.** A change of a file or of `.git` leads to a new look, whoever made
  it: the editor, the agent, or a command in any terminal. New repositories appear and deleted ones go.
- Each has a task of its own, and four are looked at at the same time. A task rests after a look, longer when it took long.
- The installed Git is asked, so it follows the settings of the user. A look changes nothing. When Git is missing, each repository says so.
- What is to pull is known only since the last fetch. Rusty does not go online by itself.

The lower half of the panel is the selected repository: conflicts, staged, changed and new files in a list each, and a message for
the next commit. Each repository keeps its own message. A click on a file opens what is different in it, and that tab follows.

- Everything that changes a repository is an `Order`, and goes through `carry_out`. It first saves what is still in the editors.
- New files are deleted into the Trash. What is discarded in others is gone, so both ask first. A pull asks while the agent works.
- When nothing is staged, a commit takes everything, and the button says so.
- A pull merges, unless Git is set up for something else. A push gives a new branch to the other side.
- An order goes on when its panel is gone, because stopping Git in the middle could damage the repository.
- Git cannot ask for a password. It uses what is saved, such as in the Keychain or the SSH agent, and otherwise says what is
  missing.
- **What is not committed stays with its branch.** Before a switch it goes into the stash of Git, under a name with the branch, and
  it comes back with the branch. The first Rusty used the same names. When it does not fit any more, it stays in the stash. A new
  branch takes it along instead.
- An unfinished merge, rebase, cherry-pick or revert is read from the files that Git leaves behind. So it does not matter whether
  Rusty or a terminal has begun it. It takes the place of the commit, with buttons to resolve, finish and give up.
- While the agent works, everything that changes files under it asks first. So do a rebase, deleting a branch and giving up.
- A repository inside of another one is never listed there as a new file, so it cannot be deleted by accident.

A file with a conflict opens in a tab of its own (`tabs/conflict`). Rusty does not read the marks that Git puts into the file. It
takes the versions of both sides from Git and lets Git merge them again, with marks that no text can have. That gives a list of
parts: those that fit, and those that differ. For each of these the user takes yours, theirs or both, and can edit the result. Then
the whole text is written and staged. A file that is no text, or that one side has deleted, is taken as a whole.

- "Yours" is always the work of the user. In a rebase Git means the opposite, and `conflicts.rs` turns it around.
- What was picked is only in the tab until the file is marked as solved. Closing the tab asks first.

The history (`tabs/history`) lists the commits of the current branch, or of another one that is picked in the list of branches, and
shows the lines of the selected commit. It is read again after every look, 200 commits at first and more when the user wants them.

- A revert is a new commit. It can end with conflicts, as a merge does. Of a merge it takes back what that brought into the branch.
- Going back is a `reset` of Git, and asks first. It keeps the changes of the later commits in the files, or drops them. Even then
  it does not touch what is not committed: when that is in the way, Git refuses. Rusty never uses `reset --hard`.
- Another branch is only looked at. To go back there, the user switches to it.

Everything that has buttons for a repository gives its orders to `ide/src/orders.rs`. That asks the user where it is needed, and
shows what Git does or why it did not work.

## Analysis of the code

Every repository of the project is analysed (`app/src/analysis`): each file of code gets a score from 1 to 10, and the reasons for
it. No model is asked for that, so it costs nothing, and the same code always gets the same score. The bar at the
bottom tells that it works.

1. `FollowCode` notices that an analysis is needed: a repository was found, a file of code changed, or there is a new commit. It
   waits until nothing changed for 3 seconds, but not longer than 30, and lets the repository wait in `Analyses`.
2. `AnalyseCode` takes what waits, one repository after the other, and the one that the user selected first. When nothing waits any
   more, it ends. The next change starts it again.
3. For each repository, the core reads the files, their imports and the last commits. Each file is measured, but only when its
   content is new. Then all files get their score together, because copies, tests and users of a file are in other files.
4. The result is in `project.analyses()`, which any part can follow. It is also saved in the folder `analyses` beside the settings. The
   next start shows that one at once, and then looks at what is different.

When the user stops `AnalyseCode`, no change starts it again. "Again" goes on with what waits, or does everything once more. What
failed is tried again with the next change.

A project of 1,800 files takes about 6 seconds the first time, and less than one after a change. It uses half of the processors at most.

### Infrastructure

Files such as Terraform, pipelines, Docker and Kubernetes are analysed with the code (`infrastructure.rs`). `RunsOn` in an
`AnalysedFile` tells them apart. The core has the rules in the crate `rusty-infra-analysis`, and `of_infrastructure.rs` has the names
and the advice for people.

- Nobody imports them, so all folders are looked through. YAML counts only when its name, folder or beginning says what it is for.
- Some rules compare files, such as a variable that no other file uses. So all are read and judged every time, which takes less
  than half a second for 4,500 files.
- A new issue about security is always worse for `code_not_worse`, whatever the score. One open door costs a good file few points.

### What the user sees of it

The Code Health tab (`ide/src/tabs/health`) shows the selected repository. `Health` in `app/src/analysis/health` makes what it
shows out of an analysis: the score of everything, the kinds of issues, the folders, and the files that fit a `Filter`. The tab
makes it once for every analysis, not whenever it is drawn.

A file that is selected says what is wrong with it and what helps. That advice is written in `advice.rs`, one for each kind of
issue, and a test sees to it that none is missing. "Improve with the agent" writes these into a new chat with the skill
`refactor`. The user sends it, so nothing is spent and nothing changes by a click alone.

The map is laid out by `map.rs` in `app/src/analysis/health`: every file is as large as its code and lies in the frame of its folder.
The tab only draws what comes out of it.

### The past

"Over time" shows how easy the code was to change at up to 40 commits of the current branch, spread over its whole history, and
which files got better or worse since one of them (`app/src/analysis/past`).

- Nothing is written down for that while the user works. `ScorePast` reads the old files from Git, without changing those on the
  disk. It starts when the user opens the list, because the first time takes as long as several analyses.
- The scores are saved in the folder `past` beside the settings. Later only new commits need one. When the limits in the rules of
  the project change, all are made again.
- Only the code counts, because nobody knows who used a file back then. The files of now get such a score as well, so it can
  differ a little from the one at the top of the tab.

### What the agent gets from it

The core has these tools for the agent that ask the app: `repo_context` (what is this, and who uses it), `blast_radius` (how far does a
change reach, who uses a name, and which tests to run) and `repo_health` (is it better or worse now). `Answers` in `app/src/analysis/answers`
answers them, with one file for each question. Without a path, they are about all repositories of the project.

- `CodeAnalysis` analyses one repository. The process in the background and the answers share it, so nothing is done twice. An
  answer always looks at what changed first, because the agent asks right after a change. That takes about half a second.
- Before a run ends, the finish check `code_not_worse` compares every changed file with its text before the run. When a file lost
  half a point or more and is below 7, or when the change breaks a rule of the project, the agent is sent back once. After that it
  may say why the code has to be like this.
- `blast_radius` also knows who uses a module of Terraform, and what a unit of Terragrunt depends on, includes and reads. `InfraGraph`
  in the core works that out from the sources.
- `infra_map` shows how the infrastructure hangs together. The agent sees it only while the skill `infrastructure` is open.
  "Improve with the agent" opens that skill for such a file.
- With `at_least`, `repo_health` counts all files below a score. A goal such as "all code at least 8" is measured with that.

### The rules of a project

`.rusty/guidelines` can hold `rules.json` with rules that are checked, such as limits, forbidden texts and imports, and `style.md`
for what only a reader can judge. The skill `guidelines` writes them. `Rules` in `rules.rs` reads those of the repository, and
otherwise those of the folder that is open. The limits count for the scores in the Code Health tab, too. When the rules cannot be
read, the tab and `repo_health` say so, and the usual limits count.

What a `.gitignore` names is left out, and so is a repository inside of another one, which is analysed for itself.

## Specs

A change can be written down before it is built: a folder with a spec, a design and tasks. The Specs tab (`ide/src/tabs/specs`)
shows these files, and `app/src/specs` finds and reads them. They have the form of the first Rusty, so old changes go on.

- Everything in the list is an `Entry` with documents: the project, a change, a capability, or a change that is over. So the tab draws
  all of them the same way.
- A `Step` is what the agent does next with a change. It is only a message for the skill `spec` of the core, which the user sends.
  *Build* begins with `/goal`, so a reviewer compares the result with the spec.
- The app writes little itself: the first files of a new change, after its Git branch was made, and the box of a task. It changes
  only this box, and only when the task is still as the user saw it.
- `place.rs` knows where the specs are: in `specs`, or in `.rusty/specs` for a folder that only holds repositories.
- No chat hears of specs by itself.

## Runs

A run is the work of the agent for one message. The Runs tab (`ide/src/tabs/runs`) shows all of them, what happened in one of
them, and what the models used over time. Nothing is saved for that. The core has every event of a run, and the chat has what was
said, so `app/src/runs` reads both and puts them together:

- `list.rs` makes a line of each run. A helper belongs to the run that worked in its chat when it began, and its tokens count there.
- `timeline/` makes the steps. An event begins a step, and a later one ends it: a model works from the moment its input was built
  until it replied, a tool from the decision about it to its result. The steps of a helper come right after the one that started it.
- `tokens.rs` adds up what was used, by day and by model.

A `Step` has `Section`s with texts and rows, and the window draws these without knowing what kinds of events there are. A new event
of the core therefore only needs a place in `timeline/`. What the core saved can be seen for each step, too.

While an agent works, the tab reads the runs again every second. It does not listen to the run, because the chat does that already,
and so it also follows a run that another window started. "Show run" in a chat sets `show_run` in the state of the app, and the tab
goes to the last run of that chat.

## Terminals

The library `alacritty_terminal` starts the shell, understands what programs print, and keeps 10,000 lines. `app/src/terminals`
is around it, so nothing else knows it. A `Terminal` takes keys, the mouse and the size, and gives a `Screen`: lines of text
in parts that look the same. `ide/src/tabs/terminal` draws that, each letter in its cell.

- Each terminal reads on a thread of its own. It only says *that* there is something new, and the window takes the newest
  `Screen` when it draws. So a program that prints a lot does not make the window slow.
- It runs the user's own shell. `Platform::shell` says which one, and `Platform::is_busy` whether a program runs in it.
- Closing a tab, opening another folder and quitting ask first when a program runs. Hiding the place stops nothing.
- Keys go to the program, except those in `keys.rs`. On a Mac ours have `cmd`, elsewhere `ctrl-shift`.
- Programs can write to the clipboard, but not read it. A question of a program for it gets no answer.
- Only addresses with `http` and files that exist can be opened with a click.
- The agent neither sees nor uses the terminals. Its commands run in the core.

## Changes of the agent

After a run, the core still has every file as it was before. `CoreChanges` asks for it when a run ends and when a chat is
opened, and puts it in the shared state. The bar in the chat and the tab with the lines both show that, so they cannot differ.

- Finished work can be undone until the next message of the chat. Work that was stopped goes on with the next message, and
  all of it can be undone afterwards.
- In the question, a file that someone else changed afterwards is not ticked, and a warning says why.
- In the mode Virtual the agent writes drafts, which are in no file until they are kept. All of them are kept or none, unless
  someone else changed one of the files: then the user is asked which. As long as there are drafts, the chat stays in this mode.
- The core refuses a chat that is in use, also for a look. So a run starts only while nobody looks (`nobody_looks`).

## The app for a Mac

`packaging/macos/make-app.sh` puts the program, the icon and `Info.plist` into a folder, which is what an app is on a Mac, and signs
it. The version comes from `Cargo.toml`.

- macOS remembers an app by its identifier, `io.github.rusty-ide`, and its certificate. Permissions and keys hang on both, so neither
  may change.
- It has the hardened runtime, which Apple wants before it approves an app. So a build at home behaves like one that is published.
  `entitlements.plist` has the one right that the programs in the terminals need.
- Publishing is not a part of it: no approval by Apple, no `update.json`, and only for the kind of processor it is built on.

## Another system

Rusty runs on macOS. For Linux or Windows, write a folder beside `crates/platform/src/macos` and name it in `lib.rs`. The
compiler says what is missing. Nothing outside that crate asks which system it is on, and a test makes sure of that.

What has to be done, as far as we know today:

| What | Linux | Windows |
| --- | --- | --- |
| Trash | Not built | Not built |
| Terminals | `unix/shell.rs` works as it is | The library supports it. `shell` and `is_busy` are missing |
| Keys | `ctrl-W`, `ctrl-S` and `ctrl-Q` are ours, but belong to the program in a terminal | The same |
| Notifications | Not built. `notify-rust` can do it | Not built. `notify-rust` can do it |
| Key store | `zbus-secret-service-keyring-store` | `windows-native-keyring-store` |
| Where the user's programs are | `unix/search_path.rs` works as it is | Programs already get the right `PATH` |
| The core: stopping a command with all it started | Works | Only the command itself is stopped |
| The core: finding programs | Works | Only `.exe`, so `npm.cmd` is not found |
| The core: repository tools and the call graph | Work | Switched off |
| Updates | `Installer` is missing. How depends on how it is published there | `Installer` is missing. A program that runs cannot be overwritten |

## Known weaknesses

- Git has to be 2.26 or newer (2020). An older one refuses to stage and to discard, and the panel shows why.
- The history has no lines that show how branches come together, and none for a single file.
- Branches of the other side can be used but not deleted, and there is no forced push. So a rebased branch that was pushed before
  needs a terminal.
- The parts that fit are shown once for all three columns, and only the result of a conflict can be edited. The rest of the file can
  be edited afterwards.
- A home folder that is a Git repository is not found around a project, because all of it would have to be watched.
- What Auto mode allowed is in the chat only until it is closed. The Runs tab still shows it.
- A model that was picked before Rusty knew efforts, or whose provider offers others now, has to be picked again to choose them.
- The efforts of a server of the user are not known, so none can be picked.
- OpenRouter lists its models to everyone, so a wrong key is only noticed with the first message.
- The address of a company's GitHub is read at the start, so changing it needs a restart.
- The interfaces return errors as text for the user. That is enough while nothing has to react to a certain error.
- When the app quits, a run that works breaks off. The core closes it the next time the project is opened.
- One window, one project. Opening another folder closes the first one.
- MCP servers cannot be signed in to in the browser (OAuth), only with a token. Each that is on is started when the page opens.
- A search shows 2,000 lines at most, and says how many more there are. It cannot replace. Drafts of virtual mode are not searched.
- Terminals are not restored after a restart. A place such as `src/main.rs:12` is searched from the folder where the terminal
  was started, also after a `cd`.
- There are two sides for tabs at most. A tab is moved with its menu or a key, not by dragging it, and the sides are not
  restored after a restart.
- After a tab was moved, some lists in it begin at the top again, such as those of Code Health. Files keep their place.
- A run that works is read again as a whole every second while the Runs tab is open. That is quick for hundreds of steps.
- In runs from before the core saved it, tools that worked at the same time all show the time of the slowest one.
- What the user types while the agent runs a command may be listed as a change of the agent.
- When the system shuts down, there are 200 ms to save. A slow disk may need longer.
- A folder without Git is not analysed, and neither are worktrees that were not opened as the project.
- Which files belong together comes from imports only. For Ruby, not even these are known. For infrastructure, only the sources in Terraform and Terragrunt are.
- "Over time" shows only the code, and not files such as Terraform.
- When one repository uses another one, `blast_radius` does not see that. Its answer says so.
- Rules about imports look at the files on the disk, so they do not see the drafts of virtual mode.
- The points of the line "Over time" have the same distance from each other, however many days are between them.
- A file that was renamed is a new one for "Over time".
- A program that writes into a folder that Git ignores can start an analysis that finds nothing new.
- The analysis of a repository that is gone stays on the disk, a few megabytes for a large one.
- A change belongs to one repository, or to the folder around several. Changes that are linked across repositories, which the first
  Rusty knew, are shown one by one.
- Whether the tasks cover the whole spec is judged by the agent and the reviewer, and not checked by the app.
- The editor does not complete code, and cannot go to a definition yet.
