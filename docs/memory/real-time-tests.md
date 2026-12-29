---
tags: [gotcha, tests]
date: 2026-12-29
---

# Real-time tests fail on a full processor

`recorder::` feeds sound to the recorder at the speed of a real device, and
`cli::` gives a command 2.5 s to end. When the whole suite ran below normal
priority next to a release build, six of them failed: a command that took 4.8 s,
gaps in the sound ("0 at 480"). Nothing was wrong with the code. On their own
they pass every time.

- A failure there that talks about a time or a gap in the sound: run that test
  alone before looking for a bug.
- To keep the PC usable during the whole suite, run it in parts. Build once
  (`cargo test --locked --no-run`), then start the test exe
  (`target/debug/deps/vale-<hash>.exe`, from the repo folder) twice: `ui::` below
  normal priority, `--skip ui::` at normal priority. That way the second part
  (4122 tests) passed in 98 s while the drawing tests kept every core busy.
- The counts of the parts must add up to what `--list` says.

Clean up after a full run: [[test-tmp-leak]]. While several agents build at once:
[[parallel-worktrees-shared-target]].
