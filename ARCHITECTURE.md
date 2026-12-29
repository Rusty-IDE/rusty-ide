# How Rusty IDE is built

Read this first. It says where things belong, and why. Each folder explains itself at the top of its first file.

## Three crates

```text
crates/ide        The window. Shows things and passes on what the user does. Knows GPUI.
    │
    ├──▶ crates/platform   What differs between macOS, Linux and Windows.
    ▼         │
crates/app ◀──┘   What Rusty can do: chats, models, projects, settings, startup.
    │             Knows neither windows nor the system it runs on.
    ▼
rusty-core        The agent. A project of its own.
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
| `Models` | Providers, their models, and API keys | `ConnectedModels`, with the core |
| `Saved<Settings>`, `Saved<Memory>` | What the user chose, and what the app remembers | `JsonFile` |
| `Step` | One thing to do at startup | The files in `startup/steps.rs` |
| `Platform`, `KeyStore` | What differs per system | `macos` in the crate `platform` |

A feature has one interface, for those who use it from outside. The parts inside a feature have none, because nobody else can
see them. An interface inside is added when a second behaviour exists, or when a test needs a made-up one.

`crates/app/src/lib.rs` is the only place that picks the behaviours.

## Settings

- **Settings** are what the user chose. They are in one file, `settings.json`, with a section per feature. A new option is a
  field with a default in `app/src/settings.rs`, and a line on the settings page.
- **Memory** is what the app noticed by itself: the last folders, and where the window was. It is in `memory.json`, so that
  nobody has to look through it to find an option.
- **Keys** are only in the key store of the system.

Every change goes through `Saved::change`, which saves it and tells everyone who shows it. A damaged file is set aside and the
user is told. It is never overwritten.

A project cannot have settings of its own yet. That is added with the first option that needs it.

## Startup

What the window cannot do without comes first: the settings, the threads and the network. This takes no noticeable time and
does not wait for anyone.

Then the window opens, and the steps run while the user can already work: the last project is opened, the key store is tried,
and the provider of the chosen model is asked for its list of models, which costs nothing. The steps run at the same time and
do not know each other. Each has a time limit. When one fails, the window says why and offers to try again, and only what
failed runs again.

A new check is a new `Step` and a line in `startup/steps.rs`. When a step first needs another one to be done before it, that is
the moment to add an order. It is not there yet.

## Another system

Rusty runs on macOS. For Linux or Windows, write a folder beside `crates/platform/src/macos` and name it in `lib.rs`. The
compiler says what is missing. Nothing outside that crate asks which system it is on, and a test makes sure of that.

What has to be done, as far as we know today:

| What | Linux | Windows |
| --- | --- | --- |
| Key store | `zbus-secret-service-keyring-store` | `windows-native-keyring-store` |
| Where the user's programs are | `unix/search_path.rs` works as it is | Programs already get the right `PATH` |
| The core: stopping a command with all it started | Works | Only the command itself is stopped |
| The core: finding programs | Works | Only `.exe`, so `npm.cmd` is not found |
| The core: repository tools and the call graph | Work | Switched off |
| Installer and updates | Not built on any system | Not built on any system |

## Known weaknesses

- The interfaces return errors as text for the user. That is enough while nothing has to react to a certain error.
- When the app quits, a run that works breaks off. The core closes it the next time the project is opened.
- One window, one project. Opening another folder closes the first one, and stops what works in it.
