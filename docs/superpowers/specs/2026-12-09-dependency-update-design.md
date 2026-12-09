# Dependency update (2026-12-09)

## Intent

Bring Vale's Rust dependencies up to date where the update is small and does
not break the app. Asked by the owner: "update kecil no 1 dan 2 boleh kalau
memang tidak merusak app".

## Approaches

- **A (picked):** every semver-compatible lockfile update plus `lopdf` 0.47 → 0.48.
- B: also `windows` / `windows-core` / `windows-numerics` 0.62 → 0.101. Rejected
  for now: 0.101 reorganises the modules by C header (`fileapi`, `handleapi`) and
  renames the features (`winnt`, `shared`), which touches 178 files and about
  1,340 `windows::` lines. That is a migration project of its own.
- C: lockfile only. Safer, but leaves `lopdf` behind for no reason.

## Scope

- `cargo update`: 33 crates move (serde, serde_json, cc, toml, sha2, log, …).
- `lopdf` 0.48: `Object::Real` now holds `f64` instead of `f32`. Two call sites
  that build a page `MediaBox` convert with `.into()`. 0.48 also drops `rand`,
  `rand_core` and `chacha20` from the tree.
- Non-goals: `windows` 0.101, any behaviour change.

## Done means

- `cargo test --locked --no-run` compiles, `sign::` and `config` tests pass.
- `cargo build --release --locked` builds; exe size recorded.
