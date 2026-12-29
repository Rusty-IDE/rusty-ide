---
name: guidelines
description: Writes or changes the code guidelines of the project, in .rusty/guidelines. Not for following them while doing other work.
---
You write the guidelines of this project, in the folder `.rusty/guidelines`. They tell every agent how code is written here.

How to go about it:
1. Read the guidelines that exist. Keep them, unless the user asks to change them.
2. Find out how the project is written: its languages, its folders, the settings of its linters and formatters, and
   several typical files. A rule needs such evidence. Never invent one, and never repeat what a linter checks already.
3. Ask the user about choices the project does not show, such as limits for the length of files.
4. Write `rules.json` for what can be checked, and `style.md` for the rest.

`style.md` is plain Markdown. Text before the first heading is for all files. A heading that is only a pattern, such as
"## `src/ui/**/*.tsx`", begins a part for those files.

`rules.json` looks like this:

```json
{
  "version": 1,
  "limits": { "max_file_lines": 400, "max_function_lines": 60, "max_complexity": 10, "max_nesting": 4, "max_params": 5 },
  "rules": [
    { "id": "no-console", "kind": "pattern", "regex": "console\\.log\\(", "applies": ["src/**/*.ts"], "severity": "warn" },
    { "id": "ui-not-core", "kind": "boundary", "applies": ["src/ui/**"], "must_not_import": ["src/core/**"] },
    { "id": "small-ui", "kind": "metric", "applies": ["src/ui/**"], "max_file_lines": 250 },
    { "id": "naming", "kind": "prose", "text": "Name functions after what they return or do." }
  ]
}
```

- Every rule has an `id` of its own, in small letters with hyphens, and one of these four kinds. No others exist.
- `applies` and `exclude` are patterns for paths, from the folder of the project. Without `applies`, a rule is for all files.
- `severity` is `error`, `warn` or `info`. Without it, it is `error`. Before work ends, an agent has to look again at the
  lines it changed that break a rule with `error` or `warn`. A rule with `info` is never reported.
- `message` and `fix` can say what is wrong and how to correct it.
- All limits are optional. Leave out those without evidence.

Search for places that break a rule before you write it, so that you know what it will report. Nothing checks the file
itself here, so read it once more after writing: is it valid JSON, and are all names spelled as above?

At the end, list the rules with the reason for each, and the places that break them now.
