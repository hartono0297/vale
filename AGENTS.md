# Agent rules

## Every code change goes through Superpowers

Superpowers (`superpowers@superpowers-marketplace`) is on for this project
(`.claude/settings.json`); Antigravity has its own copy (`agy plugin list`). Whenever I ask for a code change (new feature, bug
fix, refactor), follow its flow:

1. `superpowers:brainstorming`: settle the goal, the exact behaviour, edge cases,
   what must not change and what "done" means, with me, and wait for my OK.
2. `superpowers:writing-plans`: write the plan.
3. `superpowers:subagent-driven-development` (or `executing-plans`): implement it
   test-first (`test-driven-development`), with reviews
   (`requesting-code-review`). Use `systematic-debugging` for bugs and
   `verification-before-completion` before claiming anything works. Inside Orca,
   Orca workers do this step instead of Superpowers subagents (see "Orca or
   Claude Code"); the skills named here still apply inside each worker.
4. `superpowers:finishing-a-development-branch`: this project uses a single
   branch, so always pick **merge locally into `main`**. Then run
   `cargo test --locked` on `main`.
5. Once `main` is green and everything is merged: update the Obsidian memory and
   `README.md` (see "Tools"), commit them as "docs: update memory and README",
   and push `main`. That push is pre-approved. Deploy stays with me.
6. After the push, clean up the worktrees and branches the change left behind
   (see "Clean up worktrees").

- Put worktrees under `.claude/worktrees/` (gitignored).
- If anything is not ready (tests red, review findings open, a task unfinished),
  skip docs and push and tell me what is left.
- When it finishes, report what was merged, what was written to memory and
  README, whether `main` was pushed, what cleanup removed (and the space freed)
  or kept, what I still have to check by hand, and any open findings.
- The old `build` workflow (`.claude/workflows/build.js`) stays in the repo but
  is not used.

## Orca or Claude Code

Check once per session: if the environment variable `ORCA_CLI_COMMAND` is set,
this session runs inside Orca; otherwise it runs in plain Claude Code (the CLI
or the desktop app). The Superpowers thinking skills apply in both
(brainstorming, writing-plans, test-driven-development, systematic-debugging,
verification-before-completion, requesting-code-review). Only how the work is
run differs:

| Step | Orca | Claude Code |
|---|---|---|
| New task | a planner worker ("The Orca flow") | a new session ("Every new task starts in a new session") |
| Implement | Orca coding workers, one per plan task | `superpowers:subagent-driven-development` |
| Parallel work | workers in their own worktrees, ordered by an Orca task DAG | Superpowers subagents |
| Worktrees | made by `worker-start` | under `.claude/worktrees/` |
| Cleanup | `orca worktree rm` ("Clean up worktrees") | `git worktree remove` ("Clean up worktrees") |

Inside Orca, load the `orchestration` skill before the first Orca command and
follow it for every worker command.

### The Orca flow

1. **Planner.** For a new code-change task, the main chat (the orchestrator)
   starts a planner worker right away, without asking me, and tells me in one
   line which tab it is: `--agent claude --model claude-opus-5-5 --effort high
   --keep-open --worktree new-child --name <short-name>`. The brief holds my
   request in my own words plus what it needs from the chat, and says: "You were
   started by the orchestrator to brainstorm and plan this task with the user in
   this chat. Follow steps 1 and 2 of 'Every code change goes through
   Superpowers' in AGENTS.md. Skip 'Session start'. Do not implement and do not
   start workers. When the user approves the plan, commit the spec and the plan
   on your branch and report with `worker_done`: the plan path, your branch, the
   plan's tasks with their dependencies, and that the user approved." I talk to
   the planner in its tab; follow-ups about that task go to it with
   `orchestration send`.
2. **Gate.** The orchestrator turns the plan's tasks into Orca tasks with their
   dependencies, all behind one decision gate ("plan approved"). It resolves the
   gate only when the planner's report says I approved the plan. Nothing is
   coded before that.
3. **Coding.** One coding worker per task: `--agent antigravity --model
   gemini-4-neon --effort high --worktree new-child --name <task> --base-branch
   <planner branch>`. Tasks with no open dependency run in parallel (about 4 at
   once); a task starts once the tasks it depends on are merged into the planner
   branch. Each brief holds the task from the plan, the files it may touch, and:
   test first, run only the test filters for what it touches (not the full
   suite), `systematic-debugging` for failures, `verification-before-completion`,
   commit, then report the evidence with `worker_done`.
4. **Review.** After each task, a review worker (`--agent claude --model
   claude-opus-5-5 --effort high`) reviews that task's commits read-only with
   `requesting-code-review`. Findings go back to the coding worker with
   `orchestration send`. Once a task is clean, the orchestrator merges its branch
   into the planner branch. After the last task, one more Claude Opus high review
   covers the whole planner branch.
5. **Finish.** The orchestrator merges the planner branch into `main` locally and
   runs steps 4 to 6 of "Every code change goes through Superpowers".

## Models

| Role | Orca | Claude Code |
|---|---|---|
| Orchestrator (main chat) | Claude Opus 5.5, effort high | Claude Opus 5.5, effort high |
| Brainstorming and planning | planner worker: Claude Opus 5.5, high | the new session itself: Claude Opus 5.5, high |
| Coding, bug fixing | Antigravity `gemini-4-neon`, effort high | Superpowers' own "Model Selection" rules |
| Task review and final review | review worker: Claude Opus 5.5, high | Superpowers rules; the final whole-branch review uses Opus |

- Effort high for Claude sessions comes from `.claude/settings.json`
  (`modelSettings`). Orca passes the effort picked in its chat (`--effort`),
  which beats that file. If `CLAUDE_EFFORT` (or the session's `--effort`) is not
  `high`, tell me once in one line so I can pick "High" in Orca's chat.
- Always name the model explicitly when spawning a subagent or a worker. If a
  model cannot be selected (for example `model_not_found`), say so and ask
  before falling back to another model.

## Clean up worktrees once they are pushed

Once a branch is merged into `main` and `main` is pushed, remove its worktree
and branch:

- If a folder in the worktree is a link to a folder outside it (a Windows
  junction or a symlink, such as a shared `node_modules`), remove only the link
  first (`cmd /c rmdir "<link>"` on Windows, `rm "<link>"` elsewhere), never
  recursively: `git worktree remove` follows a junction and deletes its target.
- `git worktree remove <path>`, never `--force`. If only untracked build output
  (such as `target/`) blocks it, delete that folder first.
- `git branch -d` its branch and the tool's own `worktree-<folder>` branch,
  never `-D`. Then `git worktree prune`.
- Inside Orca, run `orca workspace cleanup preview` first, then remove each
  worktree Orca made with `orca worktree rm --worktree <selector>
  --delete-branch` (it deletes the branch only when it can prove it merged),
  never `--force`. The link rule above comes first here too.
- Skip anything not merged into `main`, with changes, or still used by a running
  session, and report it (path, branch, why). Report what was removed and
  roughly how much space it freed.

## Every new task starts in a new session

The main session only takes tasks in; the thinking happens elsewhere. When I give
a new code-change task (new feature, bug fix, refactor), do not brainstorm or
plan it here. Start a new session for it right away, without asking me first,
and tell me in one line which session it is. Inside Orca the new session is the
planner worker of "The Orca flow"; the rest of this section is for Claude Code.

- Start it with `start_session`, context `fresh`. If this session has no
  `start_session` tool, use `spawn_task` instead (the Claude desktop app shows it
  as a card; one click starts the session). The brief holds my request in my own
  words plus whatever from this conversation it needs, stands on its own, and
  says: "You were started by the main session to brainstorm and plan this task
  with the user, then implement it. Follow 'Every code change goes through
  Superpowers' in AGENTS.md. Skip 'Session start'. Do not start another session."
- A session started that way brainstorms, plans and implements in itself. This
  rule does not apply inside it, so it never spawns another one: anything I add
  or change there, even a new request, stays in that session.
- One session per task. If I give several tasks at once, start one session each.
- Follow-ups, corrections or answers about a task that already has a session go
  to that session (`SendMessage`), not to a new one.
- What is not a new task stays here: questions, explanations, reading code, and
  anything under "When not to use the flow".
- Do not brainstorm, read code for the task, or implement it in the main session
  while waiting for the new one. Only if neither `start_session` nor `spawn_task`
  exists, say so and brainstorm in the current session.

## Session start (main session only)

Runs only in the session I first talk to in this project, never in a session
started from it. If `.claude/preflight.done` does not exist, read
`.claude/setup/session-start.md` and follow its "Preflight" section. Otherwise
run no command.

## Tools (main session and every subagent)

- **RTK**: shell output goes through RTK to save tokens. The global Bash hook
  rewrites commands. Prefer `rtk git`, `rtk test`, `rtk grep`, etc., and use
  `rtk bypass <cmd>` only when a result is unusable.
- **Context7**: for any library, framework, SDK, CLI or API, look up current
  docs with the Context7 MCP (`resolve-library-id`, then `query-docs`) before
  answering or writing code. Match the version the project uses.
- **Obsidian memory**: project memory lives in the Obsidian vault at `docs/`.
  Notes go in `docs/memory/`, and the index is `docs/memory/index.md`.
  - The session that owns a task reads the index and the notes relevant to it
    before starting. A session that only hands the task off does not, and nobody
    lists the notes folder.
  - After work that taught something worth keeping (a decision, gotcha,
    convention), add or update one note per fact. Give it frontmatter with
    `tags` and `date`, `[[wikilinks]]` to related notes, and a link from the
    index. Step 5 of the Superpowers flow does this before the push.
  - Don't save what the code or git history already records. Update an
    existing note instead of creating a duplicate.

## When not to use the flow

- Questions, explanations, reading code, or planning without changes.
- Edits that are not code: docs, README, comments, config values, typos.
- When I explicitly say "do it directly" / "tanpa workflow".

## Project commands

Rust (edition 2024), Windows 11 x64 only. Needs the stable Rust toolchain with
the MSVC target (`rustup`, `cargo`); CI builds with `cargo build --release --locked`.

- Install: `rustup toolchain install stable --profile minimal` (deps come via cargo)
- Build: `cargo build --release --locked` → `target/release/vale.exe`
- Test: `cargo test --locked` (unit tests live inside `src/**` as `#[cfg(test)]` modules)
- Run locally: `cargo run --release`. The island is a single-instance UI at the
  top of the screen; stop any installed copy first (`Stop-Process -Name vale, dynamic-island`).
- Demo and debug modes for visuals (no real user data, no media keys):
  `--demo`, `--demo-editor`, `--demo-cli`, `--demo-robot`, `--demo-devices`, `--settings`.
- Release: push a `v*` tag; `.github/workflows/release.yml` builds and publishes.

## Push and release (main session, this project only)

When I say "push" or "push dan rilis", do these in order:

1. **Docs first.** Before pushing, check what landed since the last tag
   (`git log <last tag>..HEAD`) that the Obsidian memory (`docs/memory/`, index
   included) or `README.md` does not describe yet, and update them. Commit them
   as "docs: update memory and README". If nothing is missing, say so.
2. **Release** (only when I ask for a release): first write the What's new
   entry for the new version in `src/whats_new.rs` (Indonesian and English,
   2-5 plain points for users; `cargo test --locked` fails without it), then
   bump the version in `Cargo.toml`, `Cargo.lock` (`cargo update --workspace --offline`),
   `app.manifest` and `packaging/AppxManifest.xml`; run `cargo test --locked`;
   commit "chore(release): version X.Y.Z"; push `main`; then
   `git tag -a vX.Y.Z -m "Vale X.Y.Z"` and push the tag. Wait for the release
   workflow and verify that the latest release has `vale.exe`,
   `vale.exe.sha256` and the zip, and that the checksum matches.
3. **Clean up after the push.** Remove worktrees and branches that are merged
   and pushed (the rules in "Clean up worktrees once they are pushed"), and
   delete the sessions this session started for this project whose work is
   merged and pushed and that are idle. Never touch sessions of other projects
   or sessions with running work; report what was removed and what was kept.

If the tests fail, or another session is still in the middle of a code change
(implementing or merging), stop and tell me instead of pushing.
