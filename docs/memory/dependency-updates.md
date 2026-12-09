---
tags: [decision, build, dependencies, windows-rs, lopdf]
date: 2026-12-09
---

# Dependency updates

On 2026-12-09 every semver-compatible crate was updated (`cargo update`,
33 crates) and `lopdf` moved from 0.47 to 0.48. Design:
`docs/superpowers/specs/2026-12-09-dependency-update-design.md`.

- **`windows` 0.101 is left out on purpose.** `windows`, `windows-core` and
  `windows-numerics` stay on 0.62/0.3. 0.101 reorganises the modules by C
  header (`fileapi`, `handleapi`) and renames the features (`winnt`, `shared`).
  Vale uses the crate in 178 files (about 1,340 `windows::` lines) with more
  than 60 features, so moving is a migration project of its own, with a plan
  per module and a manual pass over every feature. Don't fold it into a
  routine update.
- **`lopdf` 0.48 holds `Object::Real` as `f64`**, not `f32`. Code that builds a
  real from an `f32` (the `MediaBox` in `sign/image_out.rs` and the test
  helper in `sign/window/mod.rs`) converts with `.into()`. 0.48 also drops
  `rand`, `rand_core` and `chacha20` from the tree. See [[sign-pdf-writer]].
- Checked with `cargo test --locked --no-run` (everything compiles), the
  `sign::` and `config` filters, and a release build ([[exe-size]]).
