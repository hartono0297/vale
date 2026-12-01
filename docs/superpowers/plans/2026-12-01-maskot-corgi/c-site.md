# Corgi mascot, part C: Landing page

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Required skills for every task in this part (visual and copy work):** load `antislop:antislop`, `antislop:antislop-ui`, `antislop:antislop-copywriting`, `antislop:antislop-human` and `antislop:antislop-layoutmobile` with the Skill tool **before writing the first line**, run each one's checklist before calling a task done, and check every new colour pair with antislop-human's `check_contrast` tool. A subagent that implements a task gets the same instruction in its brief.

**Goal:** Put the corgi on the landing page as the fourth mascot: a "Corgi" pick in the hero, four coat chips, the head in the hero, the live notch (Plain, Gradient, Face) and the typing card, and a fourth slot with its own short gesture in the playground's Mascots card.

**Branch:** `corgi-c`, a worktree at `.claude/worktrees/corgi-c` cut from the foundation commit on `corgi`. Touches `site/` and `scripts/check-site.py` only. It merges into `corgi` last (A, B, D, C).

**Depends on:** part 0 (foundation) only as the branch point. No Rust file is read or changed here; the site re-implements the colours by hand, as it does for the other mascots.

**Master plan:** `docs/superpowers/plans/2026-12-01-maskot-corgi.md` (shared contract, global constraints, review focus). **Spec:** `docs/superpowers/specs/2026-12-01-maskot-corgi-design.md`, section "Landing page". **Drawing:** `docs/design/maskot-corgi.html`, the `CORGI` script block. **Site rules:** `docs/memory/site-landing.md` (tokens, the contrast sweep method, rulings R1, R13, R15, R16, the cat-only list) and `docs/memory/github-pages.md`.

**Tech:** static HTML, CSS, ES5-style JS in the file's own style (`var`, `function`, the IIFE helpers `$`, `$$`, `store`, `readPref`, `loop`), Python 3 standard library for `scripts/check-site.py`. Tests are `python -I scripts/check-site.py` (structure) plus throwaway headless-Chrome scripts (behaviour and measurements), which live outside the repo and are never committed (R1). The appendix holds a tested harness for those scripts.

## Interfaces

**Consumes (fixed by the shared contract):** mascot key `corgi`; coat keys `jeruk`, `karamel`, `merle`, `krem` (default `jeruk`); sprite symbols `corgi-idle|happy|sleep`; hero body `g.m-corgi`; notch use class `u-corgi`; face marks `g.fm-corgi`; card slot `.ms[data-m=corgi]`. Coat colours from the spec's "Coats" table; nose and mouth `#33231C`; tongue `#E8818F`; eyes `#17120F`; `blush` = head mixed 50 % toward `#E8607A`; `fold` = (patch or head) mixed 14 % toward black; Merle patch `#4A5168`.

**Produces (site-internal names this part adds):**

- Custom properties on `<html>`, written by `paint('corgi')`, defaults (Jeruk) in `:root`: `--cg-head`, `--cg-earr` (right ear: the patch on Merle, else the head), `--cg-inner`, `--cg-inr` (right inner ear: Merle mixes patch and inner), `--cg-fold`, `--cg-white`, `--cg-blush`, `--cg-patch` (`#4A5168`, fixed), `--cg-pa` (`1` on Merle, else `0`).
- `clipPath#corgi-clip` (the head) in the sprite; the ear groups inside each corgi symbol carry `g.cg-el` / `g.cg-er` (the Mascots card animates them on a copy); `path.cg-tongue` in the hero body.
- Face marks parts `.fm-white`, `.fm-blush`, `.fm-patch`.
- Storage key `vale-coat-corgi` (falls out of the existing `vale-coat-<mascot>` loop).
- `.ms-grid` replaces the class `.trio` (it holds four now).
- `check-site.py`: `MASCOT_SYMBOLS`, `MASCOT_USES`, `PICKS["Mascot"]`, `HERO_BODIES` extended; new `MASCOT_SLOTS` and a "every svg with a `use.u-*` holds all four" check.

## Data this part needs (computed with the site's own maths; do not recompute by eye)

Coat table for `MASCOTS.corgi` (labels are the contract's English names; the site is in English):

| key | label | head | earr | inner | inr | fold | white | blush | pa | tint |
|---|---|---|---|---|---|---|---|---|---|---|
| `jeruk` | Orange | `#F5873A` | `#F5873A` | `#FFC2A2` | `#FFC2A2` | `#D37432` | `#FFFAF3` | `#EF745A` | `0` | `#F5873A` |
| `karamel` | Caramel | `#DB9450` | `#DB9450` | `#F6C99E` | `#F6C99E` | `#BC7F45` | `#FFF8EE` | `#E27A65` | `0` | `#DB9450` |
| `merle` | Blue merle | `#A9B4C6` | `#4A5168` | `#EFC3C9` | `#948494` | `#404659` | `#FFFAF3` | `#C98AA0` | `1` | `#A9B4C6` |
| `krem` | Cream | `#EEC68C` | `#EEC68C` | `#FFC4B4` | `#FFC4B4` | `#CDAA78` | `#FFFBF4` | `#EB9383` | `0` | `#EEC68C` |

- `inr` on Merle is `mix(patch, inner, .45)`, as in the sheet's `ear()`. `tint` is the head colour, like the octopus's; it must equal track A's `notch_colour::tint` arm for `Mascot::Corgi`. If A lands a different value, the merge into `corgi` changes `tint` here to match (the site follows the app, see [[site-landing]] "Notch colour on the site").
- Face fill (`faceFill`) is the head colour. Expected values from `initPicks`: `--n-face` = head; `--n-ink` = `#17120F` on all four (ink on fill 7.44 Jeruk, 7.40 Karamel, 8.88 Merle, 11.59 Krem); `--n-bottom` = `#4A2D19` Jeruk (t .23, cream 10.76, caption 4.56), `#44301E` Karamel (t .23, 10.72, 4.54), `#363435` Merle (t .21, 10.64, 4.51), `#3E3226` Krem (t .18, 10.70, 4.54).
- Chip swatches: Jeruk `#F5873A`, Karamel `#DB9450`, Krem `#EEC68C`, Merle two-tone `conic-gradient(#A9B4C6 0 50%, #4A5168 0)` (3.76:1 between the halves). Every chip keeps the existing 1 px `--control` ring, so the pale ones (Krem 1.48:1 on the light page) still show an edge.

Geometry: the sheet's 64-grid paths times 4 into the site's 256 grid. Pivots: left ear (76, 124), right ear (180, 124). Mood ears: idle 0, happy 6 deg, sleep 24 deg outward; sleep sits 6 lower (`BOB.sleep` 1.5 x 4). The exact markup is in Tasks C.1, C.4 and C.5; it was rendered for all four coats while writing this plan and matches the sheet.

---

### Task C.1: Corgi sprite symbols and colour defaults

**Files:**
- Modify: `scripts/check-site.py:28-36` (docstring), `:55` (`MASCOT_SYMBOLS`)
- Modify: `site/index.html:56-57` (after `#octo-sleep`, before `</svg>`)
- Modify: `site/style.css:63-72` (`:root`, after `--oc-spot`)

**Interfaces:** Consumes the sprite symbol names. Produces `#corgi-clip`, `#corgi-idle|happy|sleep`, `g.cg-el|cg-er`, the `--cg-*` defaults.

- [ ] **Step 1: Extend the check (expected to fail)**

`MASCOT_SYMBOLS` becomes, in this order:

```python
MASCOT_SYMBOLS = ["falk-idle", "falk-happy", "falk-sleep", "octo-idle", "octo-happy", "octo-sleep",
                  "corgi-idle", "corgi-happy", "corgi-sleep"]
```

Docstring: "the cat, the cockatiel and the octopus" becomes "the cat, the cockatiel, the octopus and the corgi" wherever the sprite, the picks and the bodies are described (lines 28-36; the pick and body parts are finished in C.3 and C.4).

Run: `python -I scripts/check-site.py`
Expected: exit 1 with three lines `PROBLEM index.html: the sprite has no symbol #corgi-idle` (and `-happy`, `-sleep`).

- [ ] **Step 2: Add the sprite markup**

Insert after `site/index.html` line 56 (`#octo-sleep`), each on its own line like the others:

```html
  <clipPath id="corgi-clip"><path d="M28 176Q28 106 128 106Q228 106 228 176Q228 204 204 220Q176 234 128 234Q80 234 52 220Q28 204 28 176Z"/></clipPath>
  <symbol id="corgi-idle" viewBox="0 0 256 256" overflow="visible"><g class="cg-el"><path d="M40 152C28 112 32 60 48 38Q58 26 68.8 36.8C90 58 106 80 116 112Z" stroke-width="10" stroke-linejoin="round" style="fill:var(--cg-head);stroke:var(--cg-head)"/><path d="M54.4 130C46 104 47.2 70 55.2 56Q60 49.6 65.6 55.2C80 70 92 88 98.4 112Z" style="fill:var(--cg-inner)"/></g><g class="cg-er"><path d="M216 152C228 112 226.4 84 221.6 66.4L194.4 54.4C176 72 152 88 140 112Z" stroke-width="10" stroke-linejoin="round" style="fill:var(--cg-earr);stroke:var(--cg-earr)"/><path d="M201.6 130C210 104 210.4 86 208 74.4L194.4 68C182.4 82.4 165.6 94.4 157.6 112Z" style="fill:var(--cg-inr)"/><path d="M221.6 66.4L194.4 54.4C208 46.4 230 52 247.2 79.2Q253.6 90.4 244 93.6C236 93.6 229.6 80 221.6 66.4Z" stroke-width="10" stroke-linejoin="round" style="fill:var(--cg-fold);stroke:var(--cg-fold)"/></g><path d="M28 176Q28 106 128 106Q228 106 228 176Q228 204 204 220Q176 234 128 234Q80 234 52 220Q28 204 28 176Z" style="fill:var(--cg-head)"/><g clip-path="url(#corgi-clip)" style="fill:var(--cg-patch);opacity:var(--cg-pa)"><ellipse cx="60" cy="132" rx="26" ry="18.4" transform="rotate(-20 60 132)"/><ellipse cx="196" cy="148" rx="14.4" ry="11.2"/><ellipse cx="178" cy="122" rx="9.6" ry="7.2"/></g><g style="fill:var(--cg-blush)"><ellipse cx="54.4" cy="196.8" rx="15.2" ry="9.6"/><ellipse cx="201.6" cy="196.8" rx="15.2" ry="9.6"/></g><g clip-path="url(#corgi-clip)" style="fill:var(--cg-white)"><path d="M116 104Q128 98.4 140 104L141.6 160Q136 178.4 128 178.4Q120 178.4 114.4 160Z"/><ellipse cx="128" cy="190.4" rx="20" ry="18"/><circle cx="100.8" cy="212" r="29.6"/><circle cx="155.2" cy="212" r="29.6"/><ellipse cx="128" cy="238" rx="68" ry="18"/></g><path d="M128 195.2V201.6M117.2 200.8Q122.6 208 128 201.6Q133.4 208 138.8 200.8" fill="none" stroke="#33231C" stroke-width="4.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M118.8 184.8Q128 180.4 137.2 184.8Q138 192 128 196Q118 192 118.8 184.8Z" fill="#33231C"/><g fill="#17120F"><rect x="84.8" y="140" width="22.4" height="40" rx="11.2"/><rect x="148.8" y="140" width="22.4" height="40" rx="11.2"/></g></symbol>
  <symbol id="corgi-happy" viewBox="0 0 256 256" overflow="visible"><g class="cg-el" transform="rotate(-6 76 124)"><path d="M40 152C28 112 32 60 48 38Q58 26 68.8 36.8C90 58 106 80 116 112Z" stroke-width="10" stroke-linejoin="round" style="fill:var(--cg-head);stroke:var(--cg-head)"/><path d="M54.4 130C46 104 47.2 70 55.2 56Q60 49.6 65.6 55.2C80 70 92 88 98.4 112Z" style="fill:var(--cg-inner)"/></g><g class="cg-er" transform="rotate(6 180 124)"><path d="M216 152C228 112 226.4 84 221.6 66.4L194.4 54.4C176 72 152 88 140 112Z" stroke-width="10" stroke-linejoin="round" style="fill:var(--cg-earr);stroke:var(--cg-earr)"/><path d="M201.6 130C210 104 210.4 86 208 74.4L194.4 68C182.4 82.4 165.6 94.4 157.6 112Z" style="fill:var(--cg-inr)"/><path d="M221.6 66.4L194.4 54.4C208 46.4 230 52 247.2 79.2Q253.6 90.4 244 93.6C236 93.6 229.6 80 221.6 66.4Z" stroke-width="10" stroke-linejoin="round" style="fill:var(--cg-fold);stroke:var(--cg-fold)"/></g><path d="M28 176Q28 106 128 106Q228 106 228 176Q228 204 204 220Q176 234 128 234Q80 234 52 220Q28 204 28 176Z" style="fill:var(--cg-head)"/><g clip-path="url(#corgi-clip)" style="fill:var(--cg-patch);opacity:var(--cg-pa)"><ellipse cx="60" cy="132" rx="26" ry="18.4" transform="rotate(-20 60 132)"/><ellipse cx="196" cy="148" rx="14.4" ry="11.2"/><ellipse cx="178" cy="122" rx="9.6" ry="7.2"/></g><g style="fill:var(--cg-blush)"><ellipse cx="54.4" cy="196.8" rx="15.2" ry="9.6"/><ellipse cx="201.6" cy="196.8" rx="15.2" ry="9.6"/></g><g clip-path="url(#corgi-clip)" style="fill:var(--cg-white)"><path d="M116 104Q128 98.4 140 104L141.6 160Q136 178.4 128 178.4Q120 178.4 114.4 160Z"/><ellipse cx="128" cy="190.4" rx="20" ry="18"/><circle cx="100.8" cy="212" r="29.6"/><circle cx="155.2" cy="212" r="29.6"/><ellipse cx="128" cy="238" rx="68" ry="18"/></g><path d="M123.6 205.6Q128 204.4 132.4 205.6Q133.6 217.6 128 218.4Q122.4 217.6 123.6 205.6Z" fill="#E8818F"/><path d="M128 195.2V201.6M117.2 200.8Q122.6 208 128 201.6Q133.4 208 138.8 200.8" fill="none" stroke="#33231C" stroke-width="4.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M118.8 184.8Q128 180.4 137.2 184.8Q138 192 128 196Q118 192 118.8 184.8Z" fill="#33231C"/><path d="M80.8 167.2q15.2 -21.6 30.4 0M144.8 167.2q15.2 -21.6 30.4 0" fill="none" stroke="#17120F" stroke-width="9.6" stroke-linecap="round" stroke-linejoin="round"/></symbol>
  <symbol id="corgi-sleep" viewBox="0 0 256 256" overflow="visible"><g transform="translate(0 6)"><g class="cg-el" transform="rotate(-24 76 124)"><path d="M40 152C28 112 32 60 48 38Q58 26 68.8 36.8C90 58 106 80 116 112Z" stroke-width="10" stroke-linejoin="round" style="fill:var(--cg-head);stroke:var(--cg-head)"/><path d="M54.4 130C46 104 47.2 70 55.2 56Q60 49.6 65.6 55.2C80 70 92 88 98.4 112Z" style="fill:var(--cg-inner)"/></g><g class="cg-er" transform="rotate(24 180 124)"><path d="M216 152C228 112 226.4 84 221.6 66.4L194.4 54.4C176 72 152 88 140 112Z" stroke-width="10" stroke-linejoin="round" style="fill:var(--cg-earr);stroke:var(--cg-earr)"/><path d="M201.6 130C210 104 210.4 86 208 74.4L194.4 68C182.4 82.4 165.6 94.4 157.6 112Z" style="fill:var(--cg-inr)"/><path d="M221.6 66.4L194.4 54.4C208 46.4 230 52 247.2 79.2Q253.6 90.4 244 93.6C236 93.6 229.6 80 221.6 66.4Z" stroke-width="10" stroke-linejoin="round" style="fill:var(--cg-fold);stroke:var(--cg-fold)"/></g><path d="M28 176Q28 106 128 106Q228 106 228 176Q228 204 204 220Q176 234 128 234Q80 234 52 220Q28 204 28 176Z" style="fill:var(--cg-head)"/><g clip-path="url(#corgi-clip)" style="fill:var(--cg-patch);opacity:var(--cg-pa)"><ellipse cx="60" cy="132" rx="26" ry="18.4" transform="rotate(-20 60 132)"/><ellipse cx="196" cy="148" rx="14.4" ry="11.2"/><ellipse cx="178" cy="122" rx="9.6" ry="7.2"/></g><g style="fill:var(--cg-blush)"><ellipse cx="54.4" cy="196.8" rx="15.2" ry="9.6"/><ellipse cx="201.6" cy="196.8" rx="15.2" ry="9.6"/></g><g clip-path="url(#corgi-clip)" style="fill:var(--cg-white)"><path d="M116 104Q128 98.4 140 104L141.6 160Q136 178.4 128 178.4Q120 178.4 114.4 160Z"/><ellipse cx="128" cy="190.4" rx="20" ry="18"/><circle cx="100.8" cy="212" r="29.6"/><circle cx="155.2" cy="212" r="29.6"/><ellipse cx="128" cy="238" rx="68" ry="18"/></g><path d="M128 195.2V201.6M117.2 200.8Q122.6 208 128 201.6Q133.4 208 138.8 200.8" fill="none" stroke="#33231C" stroke-width="4.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M118.8 184.8Q128 180.4 137.2 184.8Q138 192 128 196Q118 192 118.8 184.8Z" fill="#33231C"/><path d="M81.6 160q14.4 13.6 28.8 0M145.6 160q14.4 13.6 28.8 0" fill="none" stroke="#17120F" stroke-width="8.8" stroke-linecap="round" stroke-linejoin="round"/></g></symbol>
```

Notes: `overflow="visible"` keeps the folded flap's tip (it reaches x 260 at 24 deg) from being cut by the symbol's viewport. Paint order is the sheet's: ears, head, Merle patches (clipped), blush, white (clipped), tongue, mouth, nose, eyes. The eyes are the falk symbols' own pills and arcs.

- [ ] **Step 3: Colour defaults**

In `site/style.css` `:root`, after `--oc-spot: #BE6674;` (line 72), add the Jeruk defaults with a one-line comment in the file's voice (the corgi's variables, Jeruk by default, written by `site.js`): `--cg-head: #F5873A; --cg-earr: #F5873A; --cg-inner: #FFC2A2; --cg-inr: #FFC2A2; --cg-fold: #D37432; --cg-white: #FFFAF3; --cg-blush: #EF745A; --cg-patch: #4A5168; --cg-pa: 0;`. Extend the comment above `--fk-body` ("The cockatiel and the octopus") to name the corgi.

- [ ] **Step 4: Re-run and look**

Run: `python -I scripts/check-site.py` → Expected: `4 pages checked, 0 problems`, exit 0.

Look (throwaway, appendix harness): open `index.html` at 1280 x 800, inject one `<svg viewBox="0 0 256 256" width="128" height="128"><use href="#corgi-happy"/></svg>` per symbol into `document.body` with `p.evaluate`, set `--cg-*` on that wrapper for each of the four coats from the table, `Page.captureScreenshot`, and compare with the sheet (`docs/design/maskot-corgi.html`, section 1). Expected: standing left ear, folded right ear with a darker flap, blaze and cheeks inside the head, tongue only on happy, ears turned out on sleep; Merle with patches and a slate right ear.

- [ ] **Step 5: Commit**

```bash
git add site/index.html site/style.css scripts/check-site.py
git commit -m "$(cat <<'EOF'
feat(site): corgi sprite symbols and colour defaults

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task C.2: Coat data, paint and chips

**Files:**
- Modify: `site/site.js:251-294` (comment and `MASCOTS`), `:310-343` (`initMascot`: `coats` init at 314, `paint` at 323-343), `:413-442` (notch maths comment and `faceFill`)
- Modify: `site/style.css:625-645` (chip swatches)

**Interfaces:** Consumes the coat keys and the table above. Produces `MASCOTS.corgi`, the `--cg-*` writes, `vale-coat-corgi`, the corgi's `--n-face` / `--n-ink` / `--n-bottom`.

- [ ] **Step 1: Throwaway assertions first (expected to fail)**

In the scratch folder, `c2.mjs` (appendix harness) loads `http://127.0.0.1:8765/index.html` at 1280 x 800 with storage `{ 'vale-mascot': 'corgi', 'vale-coat-corgi': 'merle', 'vale-notch-style': 'face' }` and asserts:

1. `document.documentElement.dataset.mascot === 'corgi'`.
2. `getComputedStyle(document.documentElement)` gives `--cg-head` `#A9B4C6`, `--cg-earr` `#4A5168`, `--cg-inr` `#948494`, `--cg-fold` `#404659`, `--cg-pa` `1`.
3. `.coats .coat-chip` are four, `data-coat` `jeruk, karamel, merle, krem`, `aria-label` `Orange, Caramel, Blue merle, Cream`, only `merle` has `aria-pressed="true"`; each chip's `i` has a non-transparent background.
4. `--n-face` `#A9B4C6`, `--n-ink` `#17120F`, `--n-bottom` `#363435`.
5. The cat's properties are untouched: `--coat` `#E2683C`, `--earl` `#E2683C`, `--tip` `#F4EDE4` (cat-only extras keep the cat's coat).
6. Repeat with `vale-coat-corgi` = `jeruk`, `karamel`, `krem` and check `--n-bottom` = `#4A2D19`, `#44301E`, `#3E3226`; with `vale-coat-corgi` = `bogus` the coat is `jeruk`.
7. `privacy.html` with `vale-mascot` = `corgi`: `<html>` has no `data-mascot`, 0 console errors.

Run: `node c2.mjs` → Expected now: FAIL at assertion 1 (`data-mascot` is `cat`: `MASCOTS.corgi` does not exist).

- [ ] **Step 2: Implement**

- `MASCOTS.corgi` after `octo`: `{ label: 'Corgi', def: 'jeruk', coats: { ... } }` with the four rows of the table (keys `label, head, earr, inner, inr, fold, white, blush, pa, tint`; `pa` as the strings `'0'` / `'1'` like the cat's). Add a short comment above it in the file's voice: the corgi's coats are the app's "Cerah" palette, `inr` and `fold` and `blush` are precomputed from the spec's mixes, `tint` follows `notch_colour::tint`.
- Update the block comment at 251-264 ("Three mascots ...") to four, naming `--cg-*`.
- `coats` init (314): add `corgi: MASCOTS.corgi.def`.
- `paint(name)`: the trailing `else` (the octopus as catch-all) becomes `else if (name === 'octo')`, then `else if (name === 'corgi')` writes `--cg-head --cg-earr --cg-inner --cg-inr --cg-fold --cg-white --cg-blush --cg-pa` from the coat. `--cg-patch` stays the `:root` constant.
- `faceFill`: add the corgi's head (`mascot === 'corgi' ? k.head`), keeping the octopus explicit; update the comment at 413-420 ("the octopus's body; the corgi's head").
- Chip swatches after the `sea` rule in `style.css`: the four values from "Data this part needs".

- [ ] **Step 3: Re-run**

Run: `node c2.mjs` → Expected: all assertions pass, 0 console errors. Run `python -I scripts/check-site.py` → `0 problems`.

- [ ] **Step 4: Commit**

```bash
git add site/site.js site/style.css
git commit -m "$(cat <<'EOF'
feat(site): corgi coats, paint and coat chips

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task C.3: Notch icons, typing card and paws

**Files:**
- Modify: `scripts/check-site.py:56` (`MASCOT_USES`), `:90-124` (parser), `:478-491` (check)
- Modify: `site/index.html:62, 68, 72` (the three `svg.nc`), `:327` (typing card, three svgs)
- Modify: `site/style.css:405-410` (`.u-*` show and hide), `:854-856` (`.paw` fill)

**Interfaces:** Consumes `u-corgi`, the symbols. Produces corgi icons in every notch state and the typing card.

- [ ] **Step 1: Extend the check (expected to fail)**

- `MASCOT_USES = ["u-cat", "u-falk", "u-octo", "u-corgi"]`.
- New check, so the typing card is guarded too (it is not an `svg.nc`): in `handle_starttag`, for `tag == "svg"` set `a["__uses"] = []` and append `(line, a["__uses"])` to a new `self.u_sets`; for `tag == "use"`, take the nearest `svg` on `self.stack` and append every class starting with `u-` to its `"__uses"`. In `main`, next to the `svg.nc` loop: every entry with a non-empty list must equal `MASCOT_USES`, else `problem("index.html", f"line {line}: svg has <use> classes {uses}, expected {MASCOT_USES}")`. Comment: "every svg that draws the picked mascot (the notch and the typing card) holds one <use> per mascot".
- Docstring: mention the typing card.

Run: `python -I scripts/check-site.py`
Expected: exit 1; three `svg.nc has <use> classes [...]` problems (lines 62, 68, 72) and six `svg has <use> classes` problems (those three plus the three typing-card svgs on line 327).

- [ ] **Step 2: Implement**

- Append `<use class="u-corgi" href="#corgi-idle"/>` to line 62's svg, `<use class="u-corgi" href="#corgi-happy"/>` to lines 68 and 72.
- Typing card (line 327): `.ti` svg gets `<use class="u-corgi" href="#corgi-idle"/>`; the `.tw` svg gets `<use class="u-corgi" href="#corgi-idle" x="6" y="0" width="28" height="28"/>` after the octopus's (before the laptop `rect`); the `.td` svg gets `<use class="u-corgi" href="#corgi-happy"/>`.
- CSS 405-410: `.u-corgi` hidden by default with the other two; with `html[data-mascot="corgi"]` the cat, falk and octopus uses hide and `.u-corgi` shows. Every `use` shows only for its own mascot, the cat without the attribute. Update the comment.
- Paws: `html[data-mascot="corgi"] .paw { fill: var(--cg-white); }` (the spec's two white paws).

- [ ] **Step 3: Re-run**

Run: `python -I scripts/check-site.py` → `0 problems`.
Throwaway `c3.mjs`: with `vale-mascot` = `corgi`, every `use.u-corgi` has computed `display` not `none` (6 elements: three in the notch, three in the typing card) and every `use.u-cat`, `.u-falk`, `.u-octo` has `none`; `.paw` fill is `rgb(255, 250, 243)`; with `vale-mascot` = `cat` all `use.u-corgi` are `none`. Expected: pass.

- [ ] **Step 4: Commit**

```bash
git add site/index.html site/style.css scripts/check-site.py
git commit -m "$(cat <<'EOF'
feat(site): corgi in the live notch and the typing card

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task C.4: Hero pick, body, eyes, glance, label and poke words

**Files:**
- Modify: `scripts/check-site.py:28-36` (docstring), `:61-65` (`PICKS`, `HERO_BODIES`)
- Modify: `site/index.html:165` (after `g.m-octo`), `:181` (after the Octopus pick)
- Modify: `site/style.css:582-601` (bodies, eyes, eye colour), `:575-577` (purr)
- Modify: `site/site.js:1092-1099` (comment, `HERO_LABELS`), `:1176-1177` (`SAYS`), `:1391-1401` (`GLANCE` and its comment)

**Interfaces:** Consumes `g.m-corgi`, `.ey-pill`, `#corgi-clip`, `--cg-*`. Produces the fourth pick button and the corgi hero.

- [ ] **Step 1: Extend the check (expected to fail)**

```python
PICKS = {
    "Mascot": ("data-mascot", [("cat", "Cat"), ("falk", "Cockatiel"), ("octo", "Octopus"), ("corgi", "Corgi")]),
    "Notch colour": ("data-notch-style", [("plain", "Plain"), ("gradient", "Gradient"), ("face", "Face")]),
}
HERO_BODIES = ["m-cat", "m-falk", "m-octo", "m-corgi"]
```

Docstring: "a Mascot group (Cat, Cockatiel, Octopus, Corgi)" and "the g.m-cat, g.m-falk, g.m-octo and g.m-corgi bodies".

Run: `python -I scripts/check-site.py`
Expected: exit 1 with `the Mascot group has buttons [...], expected [...]` and `svg#cat bodies are ['m-cat', 'm-falk', 'm-octo'], expected [...]`.

- [ ] **Step 2: Throwaway assertions (expected to fail)**

`c4.mjs` at 1280 x 800, reduced motion off, storage empty:

1. Click `.pick[data-mascot="corgi"]` (`Input.dispatchMouseEvent` at its centre): it is `aria-pressed="true"`, the other three `false`; `data-mascot` is `corgi`; `vale-mascot` in storage is `corgi`.
2. In `#cat`: `.m-corgi` displayed, `.m-cat`, `.m-falk`, `.m-octo` not; `.ey-pill` displayed, `.ey-cat` not; computed `--eye` on `#cat` is `#17120F`.
3. `#hero-cat` `aria-label` is `Vale’s corgi. Press to poke it`.
4. Pointer to the bottom-right corner of the viewport, wait 800 ms: the `translate(x y)` in `#cat-eyes`'s `transform` attribute has `y <= 2` and `|x| <= 13.8`.
5. Five clicks on `#hero-cat` within 1.5 s: every bubble text seen is in `['wuf!', 'arf', 'hi!', 'boop']`, never `make a wish` (the wish stays the cat's).
6. Rub (pointer moves over the stage, no button) until `#cat` has `.purr`: `.cg-tongue` computed opacity is `1`; without `.purr` it is `0`.

Run: `node c4.mjs` → Expected now: FAIL at 1 (no corgi button).

- [ ] **Step 3: Implement**

- Pick button after line 181: `<button class="pick" type="button" data-mascot="corgi" aria-pressed="false">Corgi</button>`. `initPicks` needs no change.
- Hero body after line 165 (`g.m-octo`), one line:

```html
          <g class="m-corgi"><g><path d="M40 152C28 112 32 60 48 38Q58 26 68.8 36.8C90 58 106 80 116 112Z" stroke-width="10" stroke-linejoin="round" style="fill:var(--cg-head);stroke:var(--cg-head)"/><path d="M54.4 130C46 104 47.2 70 55.2 56Q60 49.6 65.6 55.2C80 70 92 88 98.4 112Z" style="fill:var(--cg-inner)"/></g><g><path d="M216 152C228 112 226.4 84 221.6 66.4L194.4 54.4C176 72 152 88 140 112Z" stroke-width="10" stroke-linejoin="round" style="fill:var(--cg-earr);stroke:var(--cg-earr)"/><path d="M201.6 130C210 104 210.4 86 208 74.4L194.4 68C182.4 82.4 165.6 94.4 157.6 112Z" style="fill:var(--cg-inr)"/><path d="M221.6 66.4L194.4 54.4C208 46.4 230 52 247.2 79.2Q253.6 90.4 244 93.6C236 93.6 229.6 80 221.6 66.4Z" stroke-width="10" stroke-linejoin="round" style="fill:var(--cg-fold);stroke:var(--cg-fold)"/></g><path d="M28 176Q28 106 128 106Q228 106 228 176Q228 204 204 220Q176 234 128 234Q80 234 52 220Q28 204 28 176Z" style="fill:var(--cg-head)"/><g clip-path="url(#corgi-clip)" style="fill:var(--cg-patch);opacity:var(--cg-pa)"><ellipse cx="60" cy="132" rx="26" ry="18.4" transform="rotate(-20 60 132)"/><ellipse cx="196" cy="148" rx="14.4" ry="11.2"/><ellipse cx="178" cy="122" rx="9.6" ry="7.2"/></g><g style="fill:var(--cg-blush)"><ellipse cx="54.4" cy="196.8" rx="15.2" ry="9.6"/><ellipse cx="201.6" cy="196.8" rx="15.2" ry="9.6"/></g><g clip-path="url(#corgi-clip)" style="fill:var(--cg-white)"><path d="M116 104Q128 98.4 140 104L141.6 160Q136 178.4 128 178.4Q120 178.4 114.4 160Z"/><ellipse cx="128" cy="190.4" rx="20" ry="18"/><circle cx="100.8" cy="212" r="29.6"/><circle cx="155.2" cy="212" r="29.6"/><ellipse cx="128" cy="238" rx="68" ry="18"/></g><path class="cg-tongue" d="M123.6 205.6Q128 204.4 132.4 205.6Q133.6 217.6 128 218.4Q122.4 217.6 123.6 205.6Z" fill="#E8818F"/><path d="M128 195.2V201.6M117.2 200.8Q122.6 208 128 201.6Q133.4 208 138.8 200.8" fill="none" stroke="#33231C" stroke-width="4.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M118.8 184.8Q128 180.4 137.2 184.8Q138 192 128 196Q118 192 118.8 184.8Z" fill="#33231C"/></g>
```

  The ear groups carry no `ear`, `el` or `er` class, so the cat's hover perk and twitch never reach them (cat-only, "Opsi 2"). Inner `g`s have no `m-` class (the checker reads `m-*` classes).
- CSS 582-601: `.cat .m-corgi` hidden by default with the other bodies; with `html[data-mascot="corgi"]` the cat body and `.ey-cat` hide, `.m-corgi` and `.ey-pill` show; `--eye: #17120F` for the corgi like the falk and octopus; no `--eye-dy` (its eyes sit at the shared place, y 140). Tongue: `.cat .cg-tongue { opacity: 0; }` and `.cat.purr .cg-tongue { opacity: 1; }` next to the purr rules. Update the comment ("Four bodies, two sets of eyes ... the corgi's face sits where the falk's does").
- `HERO_LABELS.corgi = 'Vale’s corgi'` (curly apostrophe like the others); comment at 1092-1098 lists the corgi with the falk and octopus.
- `SAYS.corgi = ['wuf!', 'arf', 'hi!', 'boop']` (no emoji).
- `GLANCE.corgi = { s: 22.4 / 26, down: 2 }`; extend the comment: the corgi's pill bottom (180) stays at or above 182, above its white cheeks (top 182.4) and the blush (186.8).

- [ ] **Step 4: Re-run**

Run: `python -I scripts/check-site.py` → `0 problems`. Run: `node c4.mjs` → all pass, 0 console errors. Screenshot the hero at 1280 x 800 and 375 x 667 with each coat (dark and light theme) and look: one head, eyes on the face, no part of the cat showing.

- [ ] **Step 5: Commit**

```bash
git add site/index.html site/style.css site/site.js scripts/check-site.py
git commit -m "$(cat <<'EOF'
feat(site): corgi pick and hero mascot

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task C.5: Face marks and the notch colour

**Files:**
- Modify: `site/index.html:63` (`svg.face-marks`, after `g.fm-octo`)
- Modify: `site/style.css:419-426` (face marks), `:438` (`.face-patch` `:not()` list)

**Interfaces:** Consumes `g.fm-corgi`, `--cg-*`, `--n-face`, `--n-ink`, `--n-bottom` from C.2. Produces the corgi's Face idle notch.

- [ ] **Step 1: Throwaway assertions (expected to fail)**

`c5.mjs` at 1280 x 800 and 375 x 667, for each corgi coat, storage `{ 'vale-mascot': 'corgi', 'vale-coat-corgi': <coat>, 'vale-coat-cat': 'calico', 'vale-notch-style': 'face' }`:

1. `#notch .fm-corgi` has computed `display` `inline`; `.fm-cat`, `.fm-falk`, `.fm-octo` `none`.
2. Both `.face-patch` spans `display: none` (the stored Calico cat must not paint patches on the corgi).
3. `#notch-clock` colour equals `--n-ink`; contrast of `--n-ink` on `--n-face` (WCAG, computed in Node) is at least 4.5 (expected 7.44, 7.40, 8.88, 11.59).
4. Merle only: `.fm-patch` opacity `1`; other coats `0`.
5. `vale-notch-style` = `gradient`: contrast of `#F4EDE4` and of `#A89A8B` on `--n-bottom` at least 5 and 4.5.

Run: `node c5.mjs` → Expected now: FAIL at 1 (no `.fm-corgi`) and at 2 (the Calico patches show on the corgi).

- [ ] **Step 2: Implement**

Append to the face-marks svg on line 63, after `g.fm-octo`:

```html
<g class="fm-corgi" transform="matrix(1.5 0 0 1.5 -18 -45)"><ellipse class="fm-patch" cx="13" cy="33" rx="7" ry="5" transform="rotate(-20 13 33)"/><ellipse class="fm-patch" cx="51" cy="36" rx="4" ry="3"/><ellipse class="fm-patch" cx="-8" cy="45" rx="5" ry="3.6"/><ellipse class="fm-blush" cx="13.6" cy="49.2" rx="3.8" ry="2.4"/><ellipse class="fm-blush" cx="50.4" cy="49.2" rx="3.8" ry="2.4"/><rect class="fm-white" x="29.2" y="-20" width="5.6" height="50"/><path class="fm-white" d="M29 26Q32 24.6 35 26L35.4 40Q34 44.6 32 44.6Q30 44.6 28.6 40Z"/><ellipse class="fm-white" cx="32" cy="47.6" rx="5" ry="4.5"/><circle class="fm-white" cx="25.2" cy="53" r="7.4"/><circle class="fm-white" cx="38.8" cy="53" r="7.4"/><ellipse class="fm-white" cx="32" cy="59.5" rx="17" ry="4.5"/><rect x="21.2" y="35" width="5.6" height="10" rx="2.8"/><rect x="37.2" y="35" width="5.6" height="10" rx="2.8"/><path d="M32 48.8V50.4M29.3 50.2Q30.65 52 32 50.4Q33.35 52 34.7 50.2" fill="none" stroke="#33231C" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/><path d="M29.7 46.2Q32 45.1 34.3 46.2Q34.5 48 32 49Q29.5 48 29.7 46.2Z" fill="#33231C"/></g>
```

The matrix maps the sheet's 64 grid (its `faceMarks` and `faceOver`) into the 60 x 40 box with the eyes at x 18 and 42 like the falk's marks. The blaze rect starts at y -20 so it runs to the notch top (the notch clips it); the chin reaches the notch's bottom edge. The `g` holds no nested `g`, because `.face-marks g { display: none }` would hide one. The eyes take the inherited `--n-ink` fill.

CSS:
- 421-423: hide `.fm-cat` for the corgi too; `html[data-mascot="corgi"] .face-marks .fm-corgi { display: inline; }`.
- After `.fm-spot`: `.face-marks .fm-white { fill: var(--cg-white); }`, `.face-marks .fm-blush { fill: var(--cg-blush); }`, `.face-marks .fm-patch { fill: var(--cg-patch); opacity: var(--cg-pa); }`.
- 438: the `:not()` list becomes `:not([data-mascot="falk"], [data-mascot="octo"], [data-mascot="corgi"])`.

- [ ] **Step 3: Re-run and look**

Run: `node c5.mjs` → all pass. Screenshot the idle notch for each coat at 1280 (190 x 34) and 375 (120 x 45) and 320 (96 x 45, marks 28 x 19): blaze to the top edge, eyes and nose readable, the clock not overlapped, Merle's left patch may be cut by the notch edge (accepted, it is a coat mark). Run `python -I scripts/check-site.py` → `0 problems`.

- [ ] **Step 4: Commit**

```bash
git add site/index.html site/style.css
git commit -m "$(cat <<'EOF'
feat(site): corgi face marks for the Face notch colour

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task C.6: Mascots card with four slots

**Files:**
- Modify: `scripts/check-site.py:28-36`, `:55-65` (new `MASCOT_SLOTS`), parser (`__init__` and `handle_starttag`), `:478-491` (check)
- Modify: `site/index.html:350-368` (the card)
- Modify: `site/style.css:914-935` (layout, outline, phone rule)
- Modify: `site/site.js:1975-2131` (`initMascotCard`)

**Interfaces:** Consumes `.ms[data-m=corgi]`, `#corgi-idle`, `#corgi-happy` with `g.cg-el|cg-er`. Produces the four-slot card and the corgi's gesture.

- [ ] **Step 1: Extend the check (expected to fail)**

`MASCOT_SLOTS = ["cat", "falk", "octo", "corgi"]`. Parser: `self.ms_slots = []`; in `handle_starttag`, a `div` with class `ms` inside an `article` whose `data-card` is `mascots` appends its `data-m`. Check: `if page.ms_slots != MASCOT_SLOTS: problem("index.html", f"the mascots card slots are {page.ms_slots}, expected {MASCOT_SLOTS} (div.ms[data-m], in order)")`. Docstring line for the card.

Run: `python -I scripts/check-site.py` → Expected: exit 1, `the mascots card slots are ['cat', 'falk', 'octo'], expected [...]`.

- [ ] **Step 2: Throwaway assertions (expected to fail)**

`c6.mjs`, storage `{ 'vale-mascot': 'corgi' }`, the card scrolled into view (`scrollIntoView`) and `.reveal` forced shown:

1. Layout at widths 280, 320, 375, 430, 600, 640, 768, 1024, 1280, 1440 (height 900): four `.ms`; the grid has 2 columns where `.play-card[data-card=mascots] .play-pic` is narrower than 510 px and 4 columns from 510 px; every `.ms` box lies inside the pic's box; no cell is empty (2 x 2 or 1 x 4); `scrollWidth <= clientWidth`.
2. Only `.ms[data-m="corgi"]` has a 2 px outline.
3. Motion: click `[data-act="story"]`; at 9.6 s the corgi slot has `.is-story` and one `svg.st-actor` holding a `g.cg-el` and a `g.cg-er`; `document.getAnimations()` has at least 3 running animations on the actor or its ears; the actor's box lies inside the slot's box. At 12.6 s no `.st-actor` remains and the button has no `aria-disabled`.
4. Reduced motion: same run, the corgi actor shows at 9.6 s with 0 animations on it.

Run: `node c6.mjs` → Expected now: FAIL at 1 (three slots).

- [ ] **Step 3: Implement the markup and copy**

- `div.trio` becomes `div.ms-grid`; add after the octopus slot:

```html
            <div class="ms" data-m="corgi">
              <div class="mn mn-peek"><span class="pi"><svg viewBox="0 0 256 256" width="20" height="20" focusable="false"><use href="#corgi-idle"/></svg><span class="clk">09:41</span></span><span class="pe"><i></i><i></i></span></div>
              <svg class="ms-big" viewBox="0 0 256 256" focusable="false"><use href="#corgi-idle"/></svg>
            </div>
```

- Heading and line (copywriting skill first; keep them this short, no em dash): `<h3>Four mascots, thirteen short stories</h3>` and `<p>A cat, a cockatiel, an octopus or a corgi. Now and then one hangs off the notch, steals a digit, naps on the clock or gets the zoomies.</p>`. Thirteen is the app's count (ten today plus the corgi's three, see R13); the card itself plays one gesture per mascot.

- [ ] **Step 4: Implement the layout**

Replace the `.trio` rules and the `max-width: 23.99em` block (style.css 918, 928-935) with:

- `.play-card[data-card="mascots"] .play-pic`: `height: auto; container: ms-pic / inline-size; display: flex; flex-direction: column; justify-content: center;` (from 40em the wide-card rule still gives it `min-height: 240px`).
- `.ms-grid`: grid, `repeat(2, minmax(0, 1fr))`, gap 10 px, padding 14 px. `.ms` 104 px tall; `.ms-big` 60 x 60 at `bottom: 8px` (today's phone sizes).
- `@container ms-pic (min-width: 510px)`: `repeat(4, minmax(0, 1fr))`, `.ms` 162 px tall, `.ms-big` 76 x 76 at `bottom: 10px` (today's slot: 190 minus the 28 px padding). 510 px gives each of four slots at least 112 px, the width where `.ms .mn` keeps its full padding.
- The outline selectors (928-929): the cat's `:not()` list gains `[data-mascot="corgi"]`, and `html[data-mascot="corgi"] .ms[data-m="corgi"]` joins the list.
- Rewrite the comment above (four mascots; 2 x 2 until four fit; why 510).

Expected widths: 2 x 2 at 280 (slots about 100 px, the compact mini notch) to the side-by-side card below about 62em; four in a row from a pic of 510 px (phones 552 to 639 px wide and desktops from about 992 px).

- [ ] **Step 5: Implement the corgi's gesture**

In `initMascotCard`:

- `if (slots.length !== 3 || !btn) return;` becomes `!== 4`; update the comment above the function (four mini notches, four stories, 12 s with `STORY_MS` 3000 unchanged).
- `actor(sym, size, flip, inline)`: when `inline` is true, append deep clones of `doc.getElementById(sym).childNodes` to the `g` instead of a `<use>`, so the ears can move; the copies hold no id (`url(#corgi-clip)` points at the sprite's clip).
- `STORIES.corgi(it, motion)`: the icon box `c = rel(it.slot, $('.pi > svg', it.slot))`; `size = 32`; `a = actor('corgi-happy', size, false, true)`; `put(a, c.l + c.w / 2 - size / 2, c.t + c.h / 2 - size / 2 + 8)` (where the hidden notch icon was, its chin below the notch's edge); append it. With `motion && a.animate`:
  - the hop, on `a`: keyframes `none`, `translateY(-5px)` at offset .15, `none` at .3, `none`; 1000 ms, `iterations: Infinity`, `easing: 'ease-in-out'`;
  - the flap (three flaps in 600 ms, then 400 ms still, as the spec's ear flap): for `g.cg-el`, `style.transformOrigin = '76px 124px'` and keyframes `rotate(-6deg)`, `rotate(-28deg)` at .1, `rotate(-6deg)` at .2, `rotate(-28deg)` at .3, `rotate(-6deg)` at .4, `rotate(-28deg)` at .5, `rotate(-6deg)` at .6, `rotate(-6deg)`; for `g.cg-er` the same with `180px 124px` and positive angles; 1000 ms, `iterations: Infinity`, `easing: 'ease-in-out'`. 6 deg is the happy symbol's own turn (the copied `transform` attribute), so frame 0 matches the still pose; 22 deg is the sheet's flap amplitude.
  - Return `[a]`. Reduced motion: the still happy head, no animation.

- [ ] **Step 6: Re-run**

Run: `python -I scripts/check-site.py` → `0 problems`. Run: `node c6.mjs` → all pass, 0 console errors. Screenshot the card at 375 x 812 and 1280 x 800 during the corgi's turn and look: ears flap outward together, a small hop, nothing cut by the slot.

- [ ] **Step 7: Commit**

```bash
git add site/index.html site/style.css site/site.js scripts/check-site.py
git commit -m "$(cat <<'EOF'
feat(site): four mascots in the mascots card, the corgi flaps and hops

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task C.7: Phone fit, fold and overflow with the corgi chosen

The review-focus item "the site picker on a 280 px phone with the corgi chosen and Face style on" is pinned here (with the Face ink numbers from C.5).

**Files:**
- Measure only. Modify `site/style.css:623-624` only if Step 2's rule fires.

**Interfaces:** Consumes the finished hero and notch. Produces the numbers for the memory note.

- [ ] **Step 1: Measure (a guard on the owner's fold rule; expected to pass, and Step 2 says what to do when it does not)**

`c7.mjs`, storage `{ 'vale-mascot': 'corgi', 'vale-notch-style': 'face' }`, reduced motion, page top, dark theme:

1. **Fold (R15):** at 375 x 667, 390 x 844, 1280 x 800, 1366 x 768 (mobile emulation below 768), the hero's `.btn-primary` bottom is at most the viewport height. Expected (measured with a fourth "Corgi" button while writing this plan): 662, 802, 705, 700, the same as today.
2. **Mascot group:** `.pick-group[aria-label=Mascot]` is one row (52 px tall, about 326 px wide) at every width from 375 up; it wraps into two rows (102 px) at 280 to 360. Wrapping there is allowed by the owner's rule because Download still shows where the rule asks for it (360 x 780: 757; 320 x 568 and 280 x 640 stay below the fold as ruled in R16).
3. **Overflow and pill clearance:** widths 280, then 320 to 1440 in 4 px steps (282 widths), height 800, with a classic 15 px scrollbar where the harness allows (else note it): `documentElement.scrollWidth <= clientWidth`; the idle `#notch` box keeps at least 12 px from `.pill-l` and `.pill-r`; the Mascot group's box lies inside `clientWidth`.
4. **280 x 640, corgi, Face:** no horizontal overflow, the notch shows the corgi marks and the clock, both groups and the four chips fit.

Run: `node c7.mjs` → Expected: all pass. Record the numbers.

- [ ] **Step 2: Tighten only if needed**

If 1. fails at any size, or the Mascot group wraps at 375 or wider: change `@media (max-width: 19.99em) { .pick { padding: 0 10px; } }` to `max-width: 23.49em` (the group is about 294 px at 10 px padding and fits from 334 px windows), rewrite its comment with the new numbers ("four buttons need 326 px at 14 px padding, 294 at 10"), re-run `node c7.mjs`, and commit:

```bash
git add site/style.css
git commit -m "$(cat <<'EOF'
fix(site): tighter pick padding on narrow phones for four mascots

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

If everything passes, update only the existing comment at line 623 (it still says "the Mascot group needs 250 px") with the measured four-button numbers and commit that one-line change with the message `docs(site): pick padding comment for four mascots` (same trailer).

---

### Task C.8: Contrast sweep and final checks

**Files:** none changed unless the sweep finds a failure (then fix in the file that owns the colour, add the failing pair to the sweep first, and commit as `fix(site): ...` with the trailer).

- [ ] **Step 1: Contrast sweep (the method in `docs/memory/site-landing.md`, "Sweep method")**

Throwaway `sweep.mjs` on the appendix harness: at every scroll step (0.3 to 0.45 of the viewport) collect every visible text element with its colour, opacity and text rects (clipped by overflow ancestors); make all text transparent, hide the fixed UI (notch, header, go-to-top), the star canvas and the walking cat; `Page.captureScreenshot`; draw the PNG into a canvas in the page and take the worst contrast of each element's colour (alpha blended) against every pixel under its rects. Thresholds 4.5, and 3 for large text (24 px, or 18.66 px bold). Leave out what the memory note leaves out (star specks, z's, the story panel while it grows). The fixed UI is swept on its own with the page text hidden.

Runs, all with `vale-mascot` = `corgi`:
- Page: index at 1280 x 800 and 375 x 812, dark and light, motion and reduced motion (8 runs), Plain, coat Jeruk.
- Notch alone: Face idle x 4 coats and Gradient idle x 4 coats, at 1280 and 375 (16 runs); Gradient clipboard state (`#notch[data-state=clipboard]`, the caption `.clip-preview` in `#A89A8B`) and greet state x 4 coats at 1280 (8 runs).

Expected: 0 failures in all 32 runs. Lowest notch values should match the table: Face clock 7.40 (Karamel), Gradient caption 4.51 (Merle). Keep one JSON per run in the scratch folder; do not commit it (R1).

- [ ] **Step 2: Contrast of the new non-text pairs** with antislop-human's `check_contrast`: each chip swatch against `--control` ring and page in both themes (the ring carries the edge), the Merle chip halves (3.76), espresso eyes on each head (7.40 to 11.59), the nose `#33231C` on each white (14.2 or more). Report them; none is a text pair, none blocks.

- [ ] **Step 3: Structure and text**

Run: `python -I scripts/check-site.py` → `4 pages checked, 0 problems`, exit 0.
Run: `git grep -n $'\u2014' -- site/` → no output.
`git diff --stat corgi...HEAD` → only `site/` and `scripts/check-site.py`.

- [ ] **Step 4: Regression pass**

Re-run `c2.mjs` to `c7.mjs` together; then, with storage empty, load index, privacy, terms and 404 at 1280 x 800 and 375 x 812, dark and light: 0 console errors, `scrollWidth <= clientWidth`, the cat is the default (`data-mascot` `cat` on index, absent on the legal pages), the Cat pick pressed, Terracotta chips. Without script (`Emulation.setScriptExecutionDisabled`): the static cat hero, no picks, no chips, the mascots card shows four slots with their idle heads.

- [ ] **Step 5: Hand back**

Report to the integration session: the commits, the numbers from C.5, C.7 and C.8 (for the `site-landing` memory update in the master plan's step 5), the hand checks left for the owner (the site on a real phone: the corgi pick, each coat in Face, the card's flap), and the tint assumption above. Do not edit `docs/memory/` or `README.md` in this branch.

---

## Appendix: throwaway browser harness (R1: keep it in the scratch folder, never in the repo)

Serve the site from the worktree root in the background: `python -I -m http.server 8765 --directory site --bind 127.0.0.1`. Node 22 or newer (built-in `WebSocket`), Chrome at the default path (or `CHROME=...`). This harness was run while writing the plan (it measured today's Download bottoms 662 / 802 / 705 / 700, matching the memory note).

```js
// cdp.mjs
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
const CHROME = process.env.CHROME || 'C:/Program Files/Google/Chrome/Application/chrome.exe';
const sleep = ms => new Promise(r => setTimeout(r, ms));
export async function launch(port = 9333) {
  const dir = mkdtempSync(join(tmpdir(), 'cdp-'));
  const proc = spawn(CHROME, ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${dir}`, '--no-first-run', 'about:blank'], { stdio: 'ignore' });
  for (let i = 0; i < 100; i++) { try { await fetch(`http://127.0.0.1:${port}/json/version`); break; } catch { await sleep(100); } }
  return { port, close() { proc.kill(); setTimeout(() => { try { rmSync(dir, { recursive: true, force: true }); } catch {} }, 500); } };
}
// o: { w, h, mobile, scheme: 'dark'|'light', reduce, storage: {key: value}, settle }
export async function open(b, url, o = {}) {
  const t = await (await fetch(`http://127.0.0.1:${b.port}/json/new?about:blank`, { method: 'PUT' })).json();
  const ws = new WebSocket(t.webSocketDebuggerUrl);
  await new Promise(r => ws.addEventListener('open', r, { once: true }));
  let id = 0; const wait = new Map(); const events = [];
  ws.addEventListener('message', e => { const m = JSON.parse(e.data); if (m.id && wait.has(m.id)) { wait.get(m.id)(m); wait.delete(m.id); } else if (m.method) events.push(m); });
  const send = (method, params = {}) => new Promise((res, rej) => { const n = ++id; wait.set(n, m => m.error ? rej(new Error(method + ': ' + m.error.message)) : res(m.result)); ws.send(JSON.stringify({ id: n, method, params })); });
  await send('Page.enable'); await send('Runtime.enable');
  await send('Emulation.setDeviceMetricsOverride', { width: o.w || 1280, height: o.h || 800, deviceScaleFactor: 1, mobile: !!o.mobile });
  await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: o.reduce ? 'reduce' : 'no-preference' }, { name: 'prefers-color-scheme', value: o.scheme || 'dark' }] });
  const origin = new URL(url).origin;
  const go = async u => { events.length = 0; await send('Page.navigate', { url: u }); for (let i = 0; i < 200 && !events.some(e => e.method === 'Page.loadEventFired'); i++) await sleep(50); };
  await go(origin + '/robots-missing.txt');
  await send('Runtime.evaluate', { expression: `localStorage.clear();${Object.entries(o.storage || {}).map(([k, v]) => `localStorage.setItem(${JSON.stringify(k)},${JSON.stringify(v)});`).join('')}` });
  await go(url);
  await sleep(o.settle ?? 400);
  const evaluate = async expr => { const r = await send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true }); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text); return r.result.value; };
  const errors = () => events.filter(e => e.method === 'Runtime.exceptionThrown' || (e.method === 'Runtime.consoleAPICalled' && e.params.type === 'error'));
  return { send, evaluate, errors, close: async () => { ws.close(); await fetch(`http://127.0.0.1:${b.port}/json/close/${t.id}`); } };
}
```

The theme is the site's own `vale-theme` storage key (`light`), not `prefers-color-scheme` (the site ignores the system scheme). Pointer and clicks: `send('Input.dispatchMouseEvent', { type: 'mouseMoved' | 'mousePressed' | 'mouseReleased', x, y, button: 'left', clickCount: 1 })`.
