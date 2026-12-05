# mise-tasks

The repository's tasks that are longer than one command, as scripts that [mise](https://mise.jdx.dev) runs.
A script's path is its task name: `check/features.sh` runs as `mise run check:features`.
Each script's `#MISE description=` line describes what it does.

`lib/` contains shell functions that tasks source, and Bun modules that Bun tasks import.
Its files are not executable.
mise runs only executable files as tasks.
A module's tests sit beside it, and `mise run test:scripts` runs them.

Short tasks, and `verify`, which runs the checks CI runs, are in [`mise.toml`](../mise.toml).

```sh
mise tasks              # every task, with its description
mise run verify         # what the pull request's CI runs
mise run oracle         # regenerate the Shiki fixtures
mise run perf:run       # Gungraun Callgrind + DHAT checks against base
```
