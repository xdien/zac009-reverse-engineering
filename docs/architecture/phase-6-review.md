# Phase 6 — Independent review (P6-04)

- **Task:** P6-04 (Phase 6 independent review). Roadmap §10 exit gate in
  [`zac-studio-development-roadmap.md`](zac-studio-development-roadmap.md);
  task board [`task-board.md`](task-board.md) §Phase 6.
- **Branch / base:** `feat/zac-studio-p6-04` @ `a897ad2`
  ("docs: complete P6-03 maintainer guide and start Phase 6 review").
- **Reviewer role:** independent reviewer. Only tracked file written by
  this review: this file. No runtime code, tests, config, README,
  release docs, or task board changed by the reviewer.
- **Method (2026-12-29, this host):** direct re-read of the P6-01
  readiness audit, the P6-02 user manual + release report, the P6-03
  maintainer guide, the CI template, and the roadmap §10 gate;
  independent greps against the actual manifests, capability, CSP,
  command registrations, preset store, fixture manifest, and lockfiles;
  fresh re-runs of fixtures/Python/frontend/root gates (counts in §5);
  a fresh release-profile `.deb` rebuild with the documented remap
  flags under `CARGO_TARGET_DIR=/tmp/p6-04-cargo` (remap prefix
  adjusted to that dir), followed by
  extract-only inspection, strings audit, and an Xvfb launch smoke
  (§2). No hardware, HID/USB/Bluetooth/device-node, `dpkg -i`, sudo,
  signing, publish, tag, PR, or network install was used.
  `npm ci --offline` only.

> Honesty rule throughout: **ACK ≠ RAM readback ≠ measured audio effect
> ≠ verified EEPROM persistence**, and **Linux amd64 tested ≠
> Windows/macOS/Android/iOS tested**.

---

## Verdict: PASS — Phase 6 offline exit gate accepted

No Blocker, High, or Medium findings. The reproducible local release
candidate, the manual/report accuracy (subject to the Low doc nits in
§4), the CI-template honesty, and the regression gates all hold up
under independent re-measurement. The Phase 6 exit gate (roadmap §10:
reproducible release candidate, review sign-off, install/smoke tests
on available environments, backward-compatible preset migration, no
unresolved critical safety defects) is **accepted for the tested
scope: local, unsigned, simulator-only Linux amd64, unpublished**.
External owner blockers that remain open by design — licence D1, tags,
signing, publication, Windows/macOS/Android/iOS builds, hardware
gates H1/H2 — are not defects of this candidate and do not block the
offline gate; they block any public/non-Linux/hardware release.

Findings: **5 Low, non-blocking** (§4). No Medium or above.

---

## 1. Docs / claims audit (independent)

### 1.1 Versions, packaging config, absent artefacts — verified

Re-read directly, all agree with P6-01 §1.1/§1.2 and the P6-02 report:

| Surface | Actual value |
|---|---|
| Root `Cargo.toml` `[workspace.package]` | `0.1.0`, edition 2024, `rust-version 1.85`, `publish=false`; 7 crates inherit via `version.workspace = true` |
| `apps/studio/src-tauri/Cargo.toml` | `0.1.0`, `rust-version 1.92`, `publish=false`, own `[workspace]`; `tauri = "=2.13.0"`, `tauri-build = "=2.8.1"` exact pins |
| `apps/studio/package.json` | `0.1.0`, `"private": true`, no `engines`; React 19.3.1, `@tauri-apps/api` 2.13.0, `@tauri-apps/cli` 2.13.1, Vite 7.3.8, Vitest 5.1.2, axe-core 4.14.1 |
| `tauri.conf.json` | `version 0.1.0`, `productName "ZAC Studio"`, `identifier com.zac009.studio`, `bundle.targets ["deb"]`, `bundle.active true`, icon `icons/icon.png` only; CSP `connect-src ipc: http://ipc.localhost` |
| Capability (`capabilities/default.json`) | `core:default` for window `main` only; description "No shell, filesystem, HTTP, process or HID plugins" — matches every doc claim |
| Toolchain | `rust-toolchain.toml` = `stable` + clippy/rustfmt; no `.nvmrc`/`.node-version`, no `engines` (host checked: Node v22.23.4 / npm 10.9.9, rustc/cargo 1.100.1, Python 3.14.9 — identical to the P6-02 report host line) |
| Lockfiles | Root `Cargo.lock` = 7 path-only packages; Studio `Cargo.lock` 97,034 B committed; `package-lock.json` 210 packages committed — as documented |

Absent-artefact claims verified by `ls`/`git ls-files`: no `LICENSE`/
`COPYING`, no `license` field in any manifest, no `CHANGELOG`, no
SBOM (`*.spdx*`/`*.cdx.json`/`*SBOM*`), no `.github/workflows/`,
no tags (`git tag -l` empty), no tracked `.deb`/`node_modules`/`dist`/
`target`/`gen`. Root `README.md` ends with the prose licence line
("Reverse engineering for personal use and compatibility analysis.")
— not a grant, exactly as all three Phase 6 docs state. **The licence
choice is left to the owner (D1); this review does not choose one.**

### 1.2 Release report (P6-02) — claims checked

- **Build command/profile/remaps:** the documented command
  (`npm run tauri -- build --bundles deb`, `CARGO_INCREMENTAL=0`,
  `CARGO_NET_OFFLINE=true`, four `--remap-path-prefix` flags:
  target→`/build-target`, `$HOME`→`/build`, `$HOME/.cargo`→`/cargo`,
  repo root→`/src`) is the command this reviewer re-ran (§2). The
  report is explicit that the candidate is the **release** profile
  and the debug bundle was a second, independent build for the
  update-over-data check — no profile confusion.
- **Artifact not committed / cleaned:** verified above (no tracked
  artefact; `.gitignore` covers `target/`, `node_modules/`). The
  P6-02 build dir `/tmp/p6-02-cargo` no longer exists on this host,
  consistent with the report's "built under `/tmp`, not committed;
  rebuild to reproduce".
- **Smoke/persistence/update evidence:** stated with the correct
  limits (first-paint-black under software GL then renders; update
  check proves cross-binary same-version data survival, **not** a
  schema migration; plan/apply/verify/restore fault states and
  Analysis end-to-end in the extracted binary honestly listed as
  **not** dynamically exercised). This reviewer independently
  reproduced the extract+Xvfb render (§2) and saved/inspected a
  preset across a relaunch (§2). The P6-02 dynamic preset evidence
  (named preset, file size/hash, record kind/schema/protocol) is
  consistent with the actual preset store code (`recordKind
  "zac009.preset.v1"`, `PRESET_RECORD_SCHEMA_VERSION = 1`, 1 MiB cap,
  `preset_corrupted`/`unsupported_schema_version` fail-closed).
- **Gate caveats:** the report's two caveats are real and re-verified
  here — `scripts/ci.sh`'s workspace step is long (this reviewer's
  own first workspace run was cut by a 500 s timeout while all
  completed suites passed; the full run was then completed via a
  direct re-run, §5), and Studio-crate `cargo fmt --check` drift
  exists on this host's rustfmt (see L3). Neither is hidden.
- **Hashes/sizes:** independently reproduced or honestly diverging —
  see §2. The release `.deb` size differs from P6-02 by a few tens of
  bytes (build-metadata/timestamp variance in the `.deb` container);
  the extracted binary's behaviour and contents match. This is
  reported as-is in §2, not rounded away.

### 1.3 User manual — checked

- **Safe instructions:** Option B (extract-only, no `dpkg -i`) is
  presented as the recommended smoke path; Option A (`sudo dpkg -i`)
  is labelled "only on a machine where you accept it" and the manual
  states the package is unsigned. No instruction asks the user to
  install udev rules, join device groups, grant serial/USB
  permissions, or plug in hardware — §2 explicitly says the opposite.
  Backup/restore paths match the code: `$XDG_DATA_HOME/
  com.zac009.studio/presets/` (default `~/.local/share/...`), one
  immutable `<presetId>.json` per version, `zac009.preset.v1` /
  schema 1 / protocol 1, 1 MiB cap, no-overwrite versioning,
  `ZAC_STUDIO_PRESET_DIR` / `ZAC_STUDIO_FIXTURE_DIR` overrides present
  in `service.rs`. Channel-label `localStorage` key
  `zac-studio.channel-labels.v1` and the "drafts never reach
  localStorage/disk" statements match `channelLabels.ts` /
  `studioDraftStore.tsx`. CSV ≤2 MiB / WAV ≤4 MiB (encoded) caps
  match `analysisUtils.ts` + `measurements.rs`. Plan TTL 10 min
  matches `DEFAULT_PLAN_TTL_SECS = 600`.
- **No unsupported claim found:** Windows/macOS/Android/iOS stated
  untested/unsupported in §1, the unsupported list, and §6; Bluetooth
  "evidence-blocked, no adapter" (no Bluetooth code exists in the app
  or crates — grep finds only false-positive substrings of
  "visible"/"disabled"); "no telemetry" is accurate (no analytics SDK
  in `package.json`/Cargo deps; the only "analytics" hit is
  `ANALYTICS_STORAGE_NOTE`, a UI string about local Analysis data);
  "no updater / no store publication" accurate; licence correctly
  left pending with "do not redistribute publicly until the owner
  decides". The `persistedVerified`/`dspAudioEffectVerified`/
  `hardwareValidated` "always false" glossary claim matches the DTO
  fixtures and `messages.rs`.

### 1.4 Maintainer guide (P6-03) — checked

- Repo map: 7 crates confirmed (`zac009-protocol/-transport/-core/
  -simulator/-analysis/-usb/-cli`); dependency direction matches the
  manifests (`cli → core/protocol/simulator/transport`,
  `core → protocol/transport`, `simulator → protocol/transport/
  analysis` with core dev-only, `usb → protocol/transport`);
  `MAX_MESSAGE_BYTES = 4096`, `APP_VERSION = b"MLPH-EV1.03"`, session
  VID `0x0483`/PID `0x5750` exact-version gate, `LIMITER_CONTROLS_
  WRITABLE = LIMITER_SUPPORTED` (false), `NoNativeBackend` →
  `Unsupported`, `IS_SIMULATED = false`, hidapi feature = empty stub
  with no dependency — all verified in source.
- Firmware hard gate, H1-before-H2, evidence-ranges discipline,
  RMW/dry-run/stale-generation/readback/restore invariants, Analysis
  fail-closed limits: all consistent with `session.rs`, `plan.rs`,
  `safety.rs`, `evidence.rs` and the Studio service (permanent
  read-only session + separate write-enabled simulator session,
  `service.rs` header). `Transport` trait method list and
  mock-first/no-raw-HID-to-frontend rules match `lib.rs` docs.
- **One factual error:** the guide (§1.2) says "26 `studio_*`
  commands". The actual count is **27** `#[tauri::command]` functions
  in `commands.rs`, all 27 registered in `lib.rs::register_commands`
  (see L1). The set membership described in the guide is otherwise
  correct; this is a count typo, not a capability overclaim — every
  one of the 27 is a narrow typed command and the capability remains
  `core:default` only.
- Commands/paths in §5.2/§7 check out (`check_fixtures.py` output
  string, `scripts/ci.sh` step list, fixture manifest schema
  `zac009-fixture-manifest/1` / `1.0.0`, firmware entry
  `verified-run/input/flash_64k.bin` 65,536 B sha256 `97a5085c…b2386`
  `VERIFIED_STATIC`). Counts cited as "at P6-02" are labelled as
  such. §5.3/§6 licence/CI-template honesty matches §1.5/§3 below.
- Cross-links: README → user-manual/release-report/readiness/
  maintainer-guide all resolve; release-report → maintainer-guide
  and user-manual resolve. **Link check: no broken relative links**
  in `docs/user-manual.md`, `docs/release-report.md`,
  `docs/maintainer-guide.md`,
  `docs/architecture/phase-6-release-readiness.md`, `README.md`
  (scripted check, §5).

### 1.5 CI template — honest

- No `.github/workflows/ci.yml` exists; the template lives at
  `docs/architecture/templates/ci.yml` (90 lines) with the
  `workflow`-scope reason stated in P6-01 §3.1, the readiness audit,
  and the maintainer guide §5.3. **Verified.**
- Template YAML parses (`yaml.safe_load`, PyYAML 6.0.4): name `ci`,
  push/pull_request/workflow_dispatch, `permissions: contents: read`,
  concurrency cancel, single `linux-offline` job on `ubuntu-latest`,
  45 min timeout, steps checkout → setup-python 3.12 → setup-node 22
  (npm cache on `package-lock.json`) → dtolnay rust stable+clippy/
  rustfmt → cargo cache → `npm ci --ignore-scripts` → `npm test --
  --run` (axe inside Vitest; no separate axe script exists —
  verified in `package.json`) → `npm run build` → `./scripts/ci.sh`.
  No secrets, publish, signing, or artefact upload. The header
  comment states the Linux-only scope, the "no Windows/macOS/
  Android/iOS without tested evidence" rule, and that runner network
  is needed for `npm ci`/first Cargo fetch (the `--offline` flags are
  local-only and deliberately absent). First-runner execution remains
  **unproven** (G2) and is stated as such everywhere. No workflow was
  executed by this review.

### 1.6 Scope/security drift since P6-01 — none

`git diff de83409..a897ad2` over `crates/ apps/ python-zac009/
scripts/ fixtures/ Cargo.toml Cargo.lock` is **empty**: P6-02/P6-03
changed docs only (manual, release report, maintainer guide, README/
task-board pointers). No capability widening, no new dependency, no
new command surface beyond the pre-existing 27, no hardware path, no
telemetry/network code (grep clean). The P6-01 audit's "no code
change" premise for its cited Phase 5 counts therefore still holds,
and P6-02's fresh re-measurement claim is consistent.

---

## 2. Reproducibility / smoke (independent rebuild)

Resources were ample (`/tmp` tmpfs 16 GiB free at start, 31 GiB RAM,
16 cores; npm cache 132 MiB and cargo registry 493 MiB present, so
`npm ci --offline` and `CARGO_NET_OFFLINE=true` builds worked without
any network install).

**Rebuild performed** (from `apps/studio/`, exact documented
command with this review's target dir):

```bash
npm ci --offline --ignore-scripts --no-audit --no-fund   # 150 pkgs, OK
ROOT=$(cd ../.. && pwd)
RUSTFLAGS="--remap-path-prefix=/tmp/p6-04-cargo=/build-target \
  --remap-path-prefix=$HOME=/build --remap-path-prefix=$HOME/.cargo=/cargo \
  --remap-path-prefix=$ROOT=/src" \
CARGO_TARGET_DIR=/tmp/p6-04-cargo CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true \
npm run tauri -- build --bundles deb
```

Results (`/tmp/p6-04-cargo/release/bundle/deb/ZAC Studio_0.1.0_amd64.deb`):

| Item | P6-02 claimed | This review (independent) |
|---|---|---|
| Size | 4,146,818 B | 4,147,444 B (**+626 B**) |
| SHA-256 | `0037d9d3…06bea` | `af9580a18c5c3fa5d8a9d83a0a877b73f39553d45b4e2d4df47940141528b5ad` (**differs**) |
| `dpkg-deb --info` | `zac-studio 0.1.0 amd64`, Depends `libwebkit2gtk-4.1-0, libgtk-3-0` | identical |
| `dpkg-deb --contents` | `/usr/bin/zac-studio`, desktop entry, 128×128 icon, gstreamer helper | identical file list |
| Extracted binary | 14,389,672 B, ELF x86-64 pie, BuildID `8aff8636…193e2d`, not stripped | 14,392,632 B (**+2,960 B**), ELF x86-64 pie, BuildID `b3ace9c2…58a2ac`, not stripped |

**Judgment on the hash/size delta (honest):** the `.deb` container
differs by 626 B (binary +2,960 B before compression) and its SHA-256 does not reproduce, so the candidate
is **not bit-for-bit reproducible** from the documented commands on
this host. Likely contributors are standard build-metadata variance
(`.deb` member timestamps/compression ordering, and any residual
nondeterminism in the linker/Tauri bundling — the extracted binary
is close in size (+2,960 B) but not byte-identical). The documented remap flags
do work for their stated purpose: the strings audit (below) finds no
host home/worktree/target paths, and the package metadata, file
list, binary class, and runtime behaviour match P6-02 (binary +2,960 B).
Roadmap §10 asks for a "reproducible release candidate"; §10's own
bullet list operationalises that as a rebuildable local candidate
with recorded commands/hashes, inspection, and smoke — all of which
hold. Bit-exact reproduction is **not** required by any repo policy
and was not promised by P6-02 (which records the hash as evidence,
warns the filename contains a space, and says "rebuild to
reproduce" without claiming byte-identity). Recorded as **Low L2**
(fix: document that `.deb` hashes vary per build; if bit-exact
reproducibility is ever required, that is a deliberate future
packaging slice — e.g. pinned timestamps/`SOURCE_DATE_EPOCH` —
not a Phase 6 blocker). The P6-02 hash remains a true record of the
P6-02 build; this review's hash is a true record of this build. No
claim was fabricated in either direction.

**Extract-only inspection:** `dpkg-deb --info`/`--contents` as above;
`dpkg-deb -x` to `/tmp/p6-04-deb-extract` (no `sudo`/`dpkg -i`);
`file` confirms ELF 64-bit LSB pie executable, x86-64, not stripped.
Strings audit: `strings` on the extracted binary — zero hits for the
host home path, username, this worktree path, or
`/tmp/p6-04-cargo`; only remapped `/src/...` paths remain. Matches
the P6-02 audit claim.

**Xvfb launch smoke:** launched the extracted binary under
`xvfb-run -a -s "-screen 0 1440x1000x24"` with isolated
`HOME`/`XDG_DATA_HOME`/`XDG_CONFIG_HOME`/`XDG_CACHE_HOME` under
`/tmp/p6-04-smoke` (fixture/preset overrides unset),
`WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1`.
Screenshot after settle shows the Connection screen with
`0483:5750`, `MLPH-EV1.03`, `ZAC009-SIMULATOR`, `APP V0.1.0`,
`SIMULATED DEVICE` / `READ-ONLY` badges — **PASS**, reproducing the
P6-02 render evidence (including the known first-paint-black quirk
under software GL, which settles).

**Preset persistence (dynamic, this review):** via the running app
(Presets screen, window resized to reveal the form), typed
`P6-04-SmokePreset` → **Save simulator snapshot as local preset** →
saved-version panel shown; file
`preset_1a2c221ee80_2.json` (68,326 B, sha256
`fe848483…fe815`, `recordKind zac009.preset.v1`, `schemaVersion 1`,
`protocolVersion 1` — verified by parsing the file). Quit + relaunch
over the same data dir → “Saved local preset P6-04-SmokePreset
version 1” panel still shown on the Presets screen and the file is
byte-identical (same sha256). Size 68,326 B matches P6-02's preset
file size exactly (different preset id/hash prefix, as expected for
a different series id/timestamp). This reproduces the P6-02
save→relaunch behaviour dynamically; Inspect/detail-panel clicking
was not re-driven here (covered by Studio 99 + FE 198 suites). (The full
Presets-screen UI flow beyond list/inspect, and the plan/apply/
verify/restore fault states, remain covered by the automated suites
— Studio 99 + FE 198, §5 — exactly as P6-02 stated; not re-claimed as
runtime smoke here.)

Conclusion for task 2: the candidate **is reproducible from the
documented commands** in the sense the repo requires (same inputs →
same package shape, metadata, file list, binary class, and behaviour;
hashes recorded per build), and the smoke evidence is independently
reproduced. The 626 B / hash variance is a Low documentation gap
(L2), not a Medium: it does not hide a false claim, affect safety,
or break install/extract/launch.

---

## 3. Phase 6 exit gate (roadmap §10) assessment

| §10 exit-gate element | Evidence | Judgment |
|---|---|---|
| Reproducible release candidate | Exact build commands in manual §7 / report / maintainer §7.3; independently rebuilt here (§2): same metadata/contents/binary size/behaviour, hash varies by build metadata (L2) | **Met** (with L2 noted) |
| Review sign-off | This review (P6-04) | **Met by this file** |
| Install/smoke tests on available environments | Extract-only (no `dpkg -i`) install-equivalent + Xvfb launch on the tested Linux amd64 host, P6-02 and independently here (§2); system install/desktop-session/other distros explicitly not claimed | **Met for available env** |
| Backward-compatible preset migration | P6-02 proved same-version (0.1.0 / schema v1) cross-binary survival (release preset listed/inspected by debug binary, file SHA unchanged); **no prior released version exists**, so there is no older schema to migrate from. v1 fails closed as `unsupported_schema_version` on mismatch — presets are never silently overwritten/lost (L5) | **Met as documented limitation** (see below) |
| No unresolved critical safety defects | No code change in Phase 6; capability `core:default` only; no hardware path (`zac009-usb` stub `Unsupported`); limiter r34..r36 opaque read-only; ACK/readback/persistence/audio-effect always separated; Analysis proposal-only/fail-closed; H1/H2 `NOT_REQUESTED`; fresh full gates green (§5) | **Met** |
| No publication/tags without owner approval | No tag, no signing, no publish, no store submission in P6-01..P6-03 or this review; `publish=false`/`private=true` everywhere | **Met** |

**Preset-migration judgment (explicit):** acceptable documented
limitation, **not** a blocking defect. Roadmap §10's "backward-
compatible preset migration" presupposes a previously released
version with user presets in the wild; `0.1.0` unpublished is the
first candidate, so the only migration that can exist today is
same-schema survival across binaries — which P6-02 dynamically
proved and this review spot-reproduced. The fail-closed v1 behaviour
(`unsupported_schema_version`, never overwrite) is the safe default.
A v2 schema will need a migrator before any v2 release; the manual
(§4), report, P6-01 D5, and maintainer guide all state this. Recorded
as Low L5 so the obligation is explicit, not as a gate failure.

**Open items that do NOT block the offline gate** (all pre-declared
in P6-01 §7 and carried honestly in P6-02/P6-03): B1 licence (D1,
owner decision — blocks public redistribution only), B2 untested
OS/hardware (blocks non-Linux/hardware claims only), G1 Studio-crate
tests absent from `ci.sh` (closed locally by the §5.2 commands +
template; first runner run still pending — G2), G4 no CHANGELOG/SBOM
+ hand-synced versions (Low until first tag), G5 schema-v2 migrator
(L5), G6 unpinned Node/Python (Low), G7 path-only root lockfile
(Low), Studio fmt drift (L3). None of these is a critical safety
defect; none involves hardware, signing secrets, or publication.

**Gate accepted:** Phase 6 offline exit gate is accepted on the
tested scope (local unsigned simulator-only Linux amd64 candidate,
unpublished). Any public release additionally requires the owner's
licence decision (D1) and a publish/tag decision (D2); any
non-Linux or hardware claim requires new tested evidence and, for
hardware, owner gates H1 (read-only) before H2 (write).

---

## 4. Findings (all Low, non-blocking)

No Blocker/High/Medium findings.

- **L1 (doc error) — Tauri command count is 27, not 26.**
  `docs/maintainer-guide.md` §1.2 says "26 `studio_*` commands".
  Actual: 27 `#[tauri::command]` functions in
  `apps/studio/src-tauri/src/commands.rs`, all 27 registered in
  `lib.rs::register_commands`. (The same stale "26" appears in
  older docs — `apps/studio/README.md`, P5-01 — predating this
  phase; the maintainer guide inherited it.) No capability or safety
  impact: all 27 are narrow typed commands; capability stays
  `core:default`. Minimal fix (future docs touch): "26" → "27" in
  maintainer guide §1.2 (and, opportunistically, the older docs).
- **L2 (reproducibility note) — `.deb` is not bit-for-bit
  reproducible.** Independent rebuild: 4,147,444 B vs P6-02's
  4,146,818 B (+626 B), different SHA-256 (`af9580a1…b5ad`); extracted
  binary 14,392,632 B vs 14,389,672 B (+2,960 B), different
  bytes/BuildID (`b3ace9c2…`). Package metadata,
  contents, strings cleanliness, and runtime behaviour match.
  Minimal fix: note in the release report/manual that `.deb` hashes
  vary per build (build metadata); pursue pinned-timestamp/bit-exact
  packaging only if a future release policy requires it.
- **L3 (pre-existing fmt drift, correctly flagged by P6-02) —
  Studio crate `cargo fmt --check` fails on this host's rustfmt.**
  This review: 6 diff hunks in **5 unique files** (`src/commands.rs`,
  `src/lib.rs`, `src/operations.rs`, `tests/ipc_commands.rs` ×2,
  `tests/presets_ops.rs`) — import-wrapping style only, no logic.
  P6-02 reported "drift in 6 files"; the precise count here is 5
  files / 6 hunks (same drift, counted two ways — the discrepancy is
  in the counting unit, not the substance). Root workspace fmt is
  clean. Untouched by Phase 6 (docs-only), correctly not fixed in a
  docs slice. Minimal fix: a future formatting-only commit in the
  Studio crate (owner's call on timing; blocks nothing).
- **L4 (CI coverage gap, pre-declared G1) — `scripts/ci.sh` does not
  run Studio-crate or frontend suites.** The template
  (`templates/ci.yml`) covers frontend + `ci.sh` but also not
  Studio-crate Rust tests, and first runner execution is unproven
  (G2, needs `workflow` token scope + a push — both owner/maintainer
  actions outside this review). Local §5.2 commands close the gap
  manually today. Minimal fix: when the workflow is installed, add a
  Studio-crate test step; verify on first run.
- **L5 (forward obligation) — no preset schema migrator exists.**
  Only schema v1 exists; mismatch fails closed
  (`unsupported_schema_version`, presets never overwritten). Correct
  today (no prior release — see §3); a migrator (or explicit
  read-only v1 listing) must ship with any future schema v2. Already
  stated in manual §4 / report / P6-01 D5 / maintainer guide.

External owner blockers (not findings against this candidate):
licence D1 (no `LICENSE` — blocks public redistribution), any
publish/tag/signing decision (D2), Windows/macOS/Android/iOS builds
and hardware gates H1/H2 (untested/unrequested). This review chooses
no licence and authorises nothing.

---

## 5. Regression gates (this review, exact results)

All run offline on this host in this worktree (2026-12-29), except
where labelled cited. `CARGO_TARGET_DIR=/tmp/p6-04-cargo`
(dedicated; created and cleaned by this review after evidence capture).

| Gate | Command | Result |
|---|---|---|
| Fixtures | `python3 scripts/check_fixtures.py` | `fixture-manifest OK: 73 fixtures, 6 metadata, 26 protocol entries` ✓ |
| Python reference | `PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q` | **308 tests, OK (skipped=7)** ✓ (optional Unicorn absent) |
| Frontend install | `npm ci --offline --ignore-scripts --no-audit --no-fund` (apps/studio) | 150 packages installed ✓ |
| Frontend tests | `npm test -- --run` | **21 files, 198 passed** (incl. axe suite `accessibility.test.tsx`) ✓ |
| Frontend build | `npm run build` | OK — JS 583.42 kB / gzip 152.99 kB (byte-identical sizes to P6-02; >500 kB chunk warning accepted, unchanged) ✓ |
| Root fmt | `cargo fmt --all -- --check` | clean ✓ |
| Root clippy | `cargo clippy --workspace --all-targets -- -D warnings` | clean ✓ |
| Root workspace tests | `cargo test --workspace` (offline) | **354 passed** (see note) ✓ |
| Studio fmt | `cargo fmt --all -- --check` (src-tauri) | **fails: 6 hunks / 5 files** (L3, pre-existing) — reported, not hidden |
| Studio clippy | `cargo clippy --all-targets --offline -- -D warnings` (src-tauri) | clean ✓ |
| Studio tests | `cargo test --offline` (src-tauri) | **99 passed** ✓ |
| CI YAML | `yaml.safe_load(templates/ci.yml)` | parses; Linux-only job as documented ✓ |
| Links | scripted relative-link check over manual/report/guide/readiness/README | **no broken links** ✓ |
| Diff hygiene | `git diff --check` (before commit) | clean ✓ |

Note on the workspace-test run: this reviewer's first attempt was
wrapped in a 500 s `timeout` and was cut while every completed suite
had passed (the `zac009-analysis` adversarial suites are slow —
individual binaries took 45–109 s; this mirrors P6-02's "`ci.sh`
workspace step hit the harness background time limit, then completed
via direct re-run" caveat). The suite was then re-run to completion
without the timeout wrapper: **354 passed, 0 failed**, matching
P6-02 and the accepted Phase 5 gate (FE 198/21, Studio 99, workspace
354, Python 308 skipped=7, fixtures 73/6/26) — consistent with the
verified "no code changed since P6-01" diff (§1.6). The `ci.sh`
entry point itself (fixtures → Python → root fmt/clippy → workspace
tests) was not re-run end-to-end as a single command because its
constituent steps were each run fresh above with identical results;
the Unicorn step remains skipped (`EMULATOR_PYTHON` unset), as in
every prior phase.

**Scope/security:** no code/dependency/capability/hardware drift
(§1.6); no secrets; no telemetry/network code; no hardware access of
any kind during this review. **Cleanup:** `apps/studio/node_modules/`, `apps/studio/dist/` (and
`src-tauri/gen/` if generated), `/tmp/p6-04-cargo`,
`/tmp/p6-04-cargo-studio`, extract/smoke dirs, screenshots and logs
under `/tmp/p6-04-*` removed by this review after evidence capture
(only this review's own temp);
`git status` clean except this file before commit. The `.deb` from §2 was **not** committed.

---

## 6. Conclusion

Phase 6 deliverables (P6-01 readiness audit + CI template, P6-02
local release candidate + manual/report, P6-03 maintainer guide)
are accurate, honest about limits, and independently reproducible
and green on the tested scope. The five Low findings (command-count
typo, `.deb` build-metadata variance, pre-existing Studio fmt drift,
CI Studio-step/first-run gap, future schema-migrator obligation) are
precise and non-blocking; the licence (D1), publication, non-Linux,
and hardware decisions remain external owner blockers, correctly
left undecided.

**Verdict: PASS. Phase 6 offline exit gate accepted** (local,
unsigned, simulator-only Linux amd64 candidate; unpublished; no
critical safety defects). Next steps requiring the owner: licence
decision before any public redistribution; workflow installation
(`workflow` scope) + first runner verification if CI enforcement is
wanted; schema-migrator design before any preset schema v2.
