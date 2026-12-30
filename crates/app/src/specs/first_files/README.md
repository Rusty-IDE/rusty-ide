# Specs

What this project can do, and what is about to change. Rusty shows these files in the tab *Specs*, and any person or agent can
work with them.

```text
project.md                   what the project is, how to work with it, and its principles
capabilities/NAME/spec.md    what the project can do now, as requirements
changes/0001-NAME/           one folder for each change
  change.md                  how far it is, and its history
  spec.md                    why, and what it must do
  design.md                  how it is built
  tasks.md                   the steps, with a box for each
  verification.md            what shows that each criterion is met
archive/                     changes that are over
```

- `spec.md` has requirements such as `### R1: Title`, each with criteria such as `- C1: WHEN the user does this THEN that
  happens.` A line `Capability: NAME (adds "Requirement")` says what becomes of it in the capabilities.
- `tasks.md` has a line for each task, such as `- [ ] **T1** Title. R1 (C1, C2) after T0`, with what to do indented below it.
