---
tags: [gotcha, tests, disk]
date: 2026-11-14
---

# Tests leave hundreds of MB in target/test-tmp

A full `cargo test --locked` leaves `target/test-tmp/` behind: about 513 MB of
`transcribe-sweep-models-<pid>` per run, plus `rec-*` folders. Repeated runs
filled the D: drive during the mascot work (2026-11-13/14). Run
`rm -rf target/test-tmp` after a full run until the tests clean up after
themselves (not fixed yet). On 2026-11-23 the main checkout's
`target/test-tmp` had grown to 18 GB (751 folders) while three sessions built
in parallel, D: hit 0 bytes free and builds failed with os error 112; deleting
only the folders whose `<pid>` is no longer running freed it.

Tests must not name a drive letter as "the drive that is not there". One of
`app::record` used `Z:\no\such\drive`: on a PC with a network share on Z: it
failed, and it made those folders on the share. Since 2026-12-29 it probes
`\\?\Volume{00000000-0000-0000-0000-000000000000}\...`, which no PC has.
