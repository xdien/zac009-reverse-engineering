# ZAC Studio — Phase 5A mobile readiness audit and offline readiness design (P5-01)

- **Audit baseline:** HEAD `0d6c7c9d78a773841481d755f728af87ee3cd018`
  (`0d6c7c9`, `docs: start Phase 5 mobile readiness and Bluetooth discovery`),
  branch `feat/zac-studio-p5-01`, worktree-clean at audit start. This
  re-verification pass was performed on top of the first P5-01 commits
  (`3d3b20e`, `0cf6bc3`; code/config at `0d6c7c9` unchanged) and corrects
  citation defects found by re-counting against source (Appendix A).
- **Audit date/time:** 2026-12-29 (host local `2026-12-29T16:51:56+07:00`,
  UTC `2026-12-29T09:51:56Z`). Probes in §2 were re-read at
  `2026-12-29T17:04:42+07:00` and again at
  `2026-12-29T17:27:50+07:00` (host local) in this re-verification pass.
- **Scope of this document:** docs-only readiness audit and design so P5-02
  (mobile offline UX/demo) and P5-03 (Bluetooth read-only research) can execute
  without assumptions. **No code, contract, test, README, build-config or
  behavior change is made by P5-01.** No hardware, HID, USB, UART, Bluetooth,
  device-node, pairing, network-install, Android SDK/NDK-install, signing or
  publishing action was performed.
- **Authority:** roadmap §9 (Phase 5) in
  [zac-studio-development-roadmap.md](zac-studio-development-roadmap.md),
  ADRs 0001/0002/0005, and the P5-01 row in
  [task-board.md](task-board.md). Hardware gates **H1/H2/H3 remain
  NOT_REQUESTED / unauthorized**.

## Executive conclusion

1. **Mobile native build on this host is blocked on missing toolchain.**
   Android SDK, NDK, `sdkmanager`, Gradle and `adb` are all absent; no Rust
   Android/iOS targets are installed; iOS requires macOS/Xcode which do not
   exist on this Linux host. **No Android APK was built; no iOS build was
   attempted; no untested build is promised.** The only mobile-shaped target
   that can be tested honestly from this host today is the **offline
   responsive web/simulator target** (Vite/React + Vitest/jsdom at
   320/360/390px widths, plus the existing Linux desktop Tauri build).
2. **The reuse architecture is already mobile-shaped.** Domain logic lives in
   std-only Rust crates behind a synchronous `Transport` trait and a narrow
   typed Tauri command bridge; the frontend talks only to typed DTOs. A
   future Android/iOS host reuses the same crates and the same React screens
   behind a native adapter; **no domain-logic rewrite is needed** (§3.1).
3. **No Bluetooth control code exists and no control protocol is evidenced.**
   The ATS2825 "dsp play" advertisement proves Bluetooth *audio* only; the
   STM32 firmware contains no Bluetooth stack. P5-03 is a read-only discovery
   gate with a stop rule, not an adapter task (§4).
4. **P5-02 work is concrete and bounded:** narrow-viewport polish, touch
   targets on the remaining small controls, routing-matrix/chart overflow
   handling, tall-page disclosure (mobile Overview is 390×24100), safe-area
   insets, and lifecycle invalidation of pending plans — all testable offline
   (§3.3–§3.4, §5).

---

## 1. Current verified baseline

### 1.1 Repository and branch

| Item | Verified value |
|---|---|
| HEAD | `0d6c7c9d78a773841481d755f728af87ee3cd018` (`0d6c7c9`) |
| Branch | `feat/zac-studio-p5-01` (base `0d6c7c9`) |
| Prior gate | Phase 4 offline exit gate **PASS** (`a374f68`, r14:
  [phase-4-review-r14.md](phase-4-review-r14.md)) |
| Firmware reference | `MLPH-EV1.03` (ZULEX ALFINE / CARDA ZAC-009) |
| Worktree at audit start | clean (`git status --short` empty) |

### 1.2 Test counts — what was actually re-run for P5-01

| Suite | P5-01 result | Source |
|---|---|---|
| Workspace Rust (`cargo test --workspace`) | **Re-run pass** (exit 0; 54 `test result: ok` lines). Re-verification re-ran it to completion with `CARGO_TARGET_DIR` under `.scratch/` and summed the result lines: **354 passed, 0 failed** — matching the r14 gate figure, now reproduced rather than merely cited. | P5-01 re-run 2026-12-29 (re-verified) + [task-board.md](task-board.md) P4-31/P4-32; [phase-4-review-r14.md](phase-4-review-r14.md) |
| Studio Rust (`apps/studio/src-tauri`) | **96 tests** — cited, not re-run separately (workspace run covers it; `apps/studio/src-tauri` is a self-contained workspace). | r14 gate; task-board P4-07…P4-31 |
| Frontend (`npm test`, Vitest/jsdom) | **186 tests / 18 files, not re-run in P5-01.** `apps/studio/node_modules` is absent and policy forbids installs in this task; re-running would require an install. Test-file inventory inspected instead: 21 files under `apps/studio/src/test/` (18 suites + `setup.ts`/`channelFixtures.ts`/`writeClientFixtures.ts`), 187 `it(`/`test(` occurrences (includes suites added across P3/P4; axe suite included). | [task-board.md](task-board.md) P4-07/P4-32; r14 gate; file inspection 2026-12-29 (re-verified 2026-12-29T17:14+07:00) |
| Python reference (`python-zac009/tests`) | **308 tests, `OK (skipped=7)`** — cited from r14 gate, not re-run in P5-01 (docs-only task; no Python change). | r14 gate; task-board P3-08 |
| Screenshots | 54 committed PNGs (29 `desktop-*`, 25 `mobile-*`) — inventory re-read in P5-01 (§3.4.1). | `apps/studio/screenshots/` |

Honesty note: P5-01 deliberately did **not** run `npm ci`, `cargo build` for
the Tauri binary, or any screenshot capture, because this task is docs-only
and mandates no `node_modules`/build artifacts be left behind. The workspace
Rust re-run above is the only executed test suite; everything else is cited
with its gate source.

### 1.3 Tauri 2 stack (pinned, inspected)

- Rust: `tauri =2.13.0`, `tauri-build =2.8.1` (`apps/studio/src-tauri/Cargo.toml`);
  `rust-version = "1.92"` for the app crate (Tauri 2.13 floor), root workspace
  MSRV `1.85`, edition 2024, `unsafe_code = "forbid"` at workspace and app level.
- Toolchain file `rust-toolchain.toml`: `stable` + `clippy`/`rustfmt`
  (host `rustc`/`cargo 1.100.1`, see §2).
- Frontend: `@tauri-apps/api 2.13.0`, `@tauri-apps/cli 2.13.1`, React
  `19.3.1`, Vite `7.3.8`, TypeScript `5.9.3`, Vitest `5.1.2`
  (`apps/studio/package.json`).
- `apps/studio/src-tauri/Cargo.toml` already declares
  `crate-type = ["lib", "cdylib", "staticlib"]` — the shape Tauri mobile
  hosts link against — but **no `gen/` mobile project exists** (confirmed:
  `apps/studio/src-tauri/gen` absent; no `*.gradle`, `AndroidManifest.xml`,
  `*.xcodeproj` or `Podfile` anywhere under `apps/studio`).

### 1.4 Capabilities and command boundary (inspected)

- Capability file `apps/studio/src-tauri/capabilities/default.json`:
  `windows: ["main"]`, `permissions: ["core:default"]` **only** — no shell,
  filesystem, HTTP, process, HID or Bluetooth plugin permission is granted or
  installed. This is the correct starting posture for mobile: a mobile host
  must add capabilities explicitly per-feature, never broaden by default.
- Command boundary (`apps/studio/src-tauri/src/commands.rs`, 26
  `#[tauri::command]` attributes; handler list registered by
  `register_commands` in `apps/studio/src-tauri/src/lib.rs:53`): **26 typed
  commands** —
  `studio_connection`, `studio_diagnostics`, `studio_diagnostics_trace`,
  `studio_diagnostics_export`, `studio_read_channel`, `studio_overview`,
  `studio_snapshot_capture`, `studio_presets_list`, `studio_preset_save`,
  `studio_preset_get`, `studio_preset_delete`,
  `studio_preset_load_snapshot`, `studio_compare`, `studio_plan_apply`,
  `studio_execute_plan`, `studio_verify_state`, `studio_plan_restore`,
  `studio_execute_restore`, `studio_measurement_import_csv`,
  `studio_measurement_import_wav`, `studio_measurement_list`,
  `studio_measurement_preview`, `studio_measurement_delete`,
  `studio_auto_eq_propose`, `studio_auto_ta_manual`,
  `studio_auto_ta_acoustic`. The frontend reaches them only through the
  narrow typed client in `apps/studio/src/api/client.ts` (`invoke<T>(...)`
  per command; no raw shell/bridge). No event-emitting lifecycle command
  exists yet — relevant to §3.2.
- Session model (`apps/studio/src-tauri/src/service.rs`): two
  `Session<SimulatorTransport>` instances over one shared in-memory simulator
  — a permanent `WritePolicy::ReadOnly` session for reads, and a separate
  write-enabled simulator session used only by explicit confirmed
  apply/restore. Pending plans/snapshots live in `HashMap`s inside
  `ReadyState`, guarded by `StudioService.inner: Mutex<Inner>`
  (`plans: HashMap<String, StoredPlan>` at `service.rs:64,89`).
- Window config (`apps/studio/src-tauri/tauri.conf.json`): single window,
  `1280×840`, `minWidth 360`, `minHeight 600`, bundle targets `["deb"]` only;
  CSP `default-src 'self'` with IPC connect only. No mobile bundle target is
  configured (correct: untested targets must not be declared).

### 1.5 What does not exist

- **No Bluetooth code:** `grep` over `crates/`, `apps/studio/src-tauri/src/`,
  `apps/studio/src/` finds only (a) doc comments anticipating future
  BLE/SPP adapters (`crates/zac009-transport/src/lib.rs`,
  `crates/zac009-core/src/session.rs`), (b) a CLI test asserting
  `--transport bluetooth` is *rejected* (`crates/zac009-cli/src/args.rs`,
  `tests/cli.rs`), (c) Auto-TA refusal semantics for an uncalibrated
  Bluetooth *audio path* (`bluetooth_path` calibration flag — a latency
  guard, not a control transport), and (d) the diagnostics unsupported-list
  string `"Bluetooth/mobile transport: not implemented; no control protocol
  is assumed."` (`apps/studio/src-tauri/src/messages.rs:32`). No
  GATT/SPP/RFComm implementation, no pairing code, no Bluetooth permission.
- **No mobile lifecycle handling:** `grep` for `visibilitychange`,
  `pageshow`/`pagehide`, suspend/resume hooks in `apps/studio/src` and
  `src-tauri/src` returns nothing (re-verified empty). There is no
  background/foreground, suspend/resume, or disconnect-invalidation path
  today (§3.2 designs it).
- **No native mobile project:** no `gen/android`, no Xcode project, no
  signing config, no keystore handling (§2).

### 1.6 Desktop/Linux is the only exercised target

Per ADR-0005 ("implement and test on the available Linux environment first"),
the exercised targets are Linux desktop (Tauri/WebKitGTK, Xvfb screenshot
harness, `.deb` smoke in P3-07) and the offline web/simulator frontend
(Vitest/jsdom). Windows/macOS builds, Android and iOS are **untested** and
must be reported as such until actually built and smoke-tested.

---

## 2. Toolchain audit — host truth (probed 2026-12-29, nothing installed)

All probes were read-only (`-version`, `which`, env read, `ls`, `rustup show`).
No install, download, SDK fetch or network operation was performed.

### 2.1 Probe results (exact commands and outcomes)

| Probe | Command | Result on this host |
|---|---|---|
| Java runtime | `java -version` | ✅ `openjdk version "17.0.21.1" 2026-11-17` (Ubuntu 26.04.1) |
| Java compiler | `javac -version` | ✅ `javac 17.0.21.1` |
| `JAVA_HOME` | env read | ⚠️ **unset** (JDK 17 present via PATH, but `JAVA_HOME` not exported — Android/Gradle tooling expects it set) |
| Android env | `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `ANDROID_NDK_HOME`, `ANDROID_NDK_ROOT` | ❌ **all unset** |
| SDK locations | `ls ~/Android/Sdk /opt/android-sdk /usr/lib/android-sdk` | ❌ **none exist** |
| SDK manager | `which sdkmanager; sdkmanager --version` | ❌ `sdkmanager not found` |
| Gradle | `which gradle; gradle --version` | ❌ `gradle not found` (no system Gradle; a future Tauri Android project would generate its wrapper, which still needs the SDK + JDK) |
| `adb` | `which adb; adb --version` | ❌ `adb not found` |
| Rust | `cargo --version; rustc --version` (after `export PATH="$HOME/.cargo/bin:$PATH"`; cargo is not on the default shell `PATH`) | ✅ `cargo 1.100.1`, `rustc 1.100.1` |
| Active toolchain | `rustup show active-toolchain` | `stable-x86_64-unknown-linux-gnu` (overridden by repo `rust-toolchain.toml`) |
| Installed targets | `rustup target list --installed` | `x86_64-unknown-linux-gnu` (host), `x86_64-pc-windows-gnu` — **only these two** |
| Android targets | `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android` | ❌ **none installed** |
| iOS targets | `aarch64-apple-ios`, `aarch64-apple-ios-sim`, `x86_64-apple-ios` | ❌ **none installed** |
| macOS/Xcode | `uname -a`; `which xcodebuild xcrun swift`; `/Applications/Xcode.app` | ❌ Linux `x86_64` host (`Linux 7.0.0-48-generic`); no Xcode tooling; no macOS |
| Node | `node -v; npm -v` | ✅ `v22.23.4` / `10.9.9` (frontend dev only; no `node_modules` installed) |

### 2.2 What Tauri 2 mobile builds require (official-docs baseline)

Per the Tauri 2 mobile documentation (prerequisites for `tauri android …` /
`tauri ios …`), a build host needs:

**Android (`tauri android init` / `tauri android build`):**
JDK 17+ (`JAVA_HOME` set), Android SDK command-line tools with
`platform-tools` (`adb`), a platform + build-tools package matched to the
generated project's `compileSdk`, an NDK (Tauri's Android template pins a
specific NDK major — r26/r27-series at Tauri 2.13 generation time; the exact
pin is whatever the generated Gradle project declares and must be read from
that generated file at init time, not assumed), Rust targets
`aarch64-linux-android` (required), `armv7-linux-androideabi` and
`x86_64-linux-android` (for armv7 devices / x86_64 emulators), and — for a
release build — a signing keystore; a debug build uses the auto-generated
debug keystore. `tauri android init` generates `src-tauri/gen/android`
(Gradle wrapper, manifest, Kotlin host) — **none of which exists in this repo**.

**iOS (`tauri ios init` / `tauri ios build`):**
macOS with Xcode (from the App Store / Apple Developer toolchain), CocoaPods,
Rust targets `aarch64-apple-ios` (device) / `aarch64-apple-ios-sim` +
`x86_64-apple-ios` (simulators), and for device distribution an Apple
Developer signing identity; simulator-only builds still need Xcode + the iOS
simulator runtime. **None of this can exist on a Linux host.**

### 2.3 Installed-vs-missing matrix and verdict

| Requirement | This host | Verdict |
|---|---|---|
| JDK 17 (`java`/`javac`) | Present (17.0.21.1), `JAVA_HOME` unset | ⚠️ Present but unwired |
| Android SDK + `sdkmanager` + `adb` | Absent | ❌ **Blocking** |
| Android NDK | Absent | ❌ **Blocking** |
| Rust Android targets | Absent | ❌ **Blocking** |
| Tauri Android project (`gen/android`) | Absent (not generated) | ❌ Not started; generation requires the SDK above |
| Gradle | Absent (wrapper would be generated by `tauri android init`) | ❌ Follows from SDK absence |
| macOS + Xcode + CocoaPods | Absent (Linux host) | ❌ **iOS impossible here** |
| Rust iOS targets | Absent | ❌ **Blocking** |
| Signing keystore / Apple identity | None (and none may be created/committed by this task) | ❌ Release signing unavailable |

**Verdict (honest): Android build = blocked on missing toolchain; iOS build =
blocked on macOS/Xcode.** P5-01 does not claim any APK/IPA was built. P5-02's
verifiable target from this host is the offline responsive web/simulator demo
(Vite dev/preview + Vitest at mobile widths) and the existing Linux desktop
build — and P5-02 acceptance must phrase mobile evidence exactly that way.

### 2.4 Reproducible future-operator commands (NOT run now)

For an operator-authorized environment with network + install permission.
Versions are gates: stop and re-audit if a pinned version differs.

```bash
# --- Android (Linux/macOS host with network approval) ---
export JAVA_HOME=/usr/lib/jvm/java-17-openjdk-amd64   # adjust to the installed JDK 17 path; verify: java -version
# 1. Install Android command-line tools (from developer.android.com) into ~/Android/Sdk/cmdline-tools/latest/
export ANDROID_HOME=$HOME/Android/Sdk
export ANDROID_SDK_ROOT=$ANDROID_HOME
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$PATH"
sdkmanager --licenses   # accept; then install the exact platform/build-tools the generated project pins, e.g.:
sdkmanager "platform-tools" "platforms;android-35" "build-tools;35.0.0" "ndk;27.2.12479018"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/27.2.12479018"
# 2. Rust mobile targets
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
# 3. Verify before generating anything
java -version && adb --version && sdkmanager --version && rustup target list --installed
# 4. Generate + build (creates src-tauri/gen/android; commit the generated project only after review)
cd apps/studio && npm ci   # exact lockfile install; Tauri CLI is a devDependency (@tauri-apps/cli 2.13.1)
npx tauri android init
#    Read the generated compileSdk / NDK pin (gen/android/build.gradle.kts, gradle.properties,
#    app/build.gradle.kts). If the NDK pin differs from the install above, reinstall the pinned NDK — do not edit the pin blindly.
npx tauri android build --debug        # debug APK (auto debug keystore); release signing is a separate owner-approved step
adb devices                            # device/emulator must be attached by the operator; no device = no device claim
adb install src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
```

```bash
# --- iOS (macOS host only) ---
# Gate 0: uname = Darwin, Xcode installed from the App Store, `xcodebuild -version` succeeds.
xcode-select --install                  # if prompted and operator-approved
sudo gem install cocoapods              # or the Homebrew-managed equivalent the operator already uses
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
cd apps/studio && npm ci
npx tauri ios init                      # generates src-tauri/gen/apple (Xcode project)
npx tauri ios build                     # simulator/device per Xcode scheme; device needs an Apple signing identity
```

Gates for any future mobile build claim: (a) the generating command's exact
output is recorded, (b) the artifact path + size/hash are recorded, (c) the
app actually launches on the named emulator/device (screenshot or adb/xcrun
log), (d) simulator-only mode is visibly identified in-app. A compile-only
success is **not** a tested-target claim (ADR-0005).

---

## 3. Mobile readiness architecture assessment

### 3.1 Reuse map — no domain-logic rewrite

Current layers (all inspected at HEAD `0d6c7c9`) and their mobile-host mapping:

| Current layer | Path | Mobile mapping |
|---|---|---|
| Wire codecs, checksums, typed errors | `crates/zac009-protocol` | Reused as-is (pure, std-only). A future BLE/SPP codec is a *new* framing beside it (ADR-0002), not a rewrite. |
| Transport trait + typed errors | `crates/zac009-transport` (`Transport::{identity,state,send,receive,close}`, `MAX_MESSAGE_BYTES = 4096`) | The native-adapter seam. Android/iOS adapters implement this trait (via Kotlin/Swift → Rust FFI, or a Rust adapter behind a platform bridge) without touching core. |
| Session, plans, safety policy, RMW/backup | `crates/zac009-core` (`Session<T: Transport>`, `WritePlan`, confirmation binding) | Reused as-is. Single-owner worker semantics (ADR-0002) carry over to a mobile I/O worker. |
| Stateful simulator device/transport | `crates/zac009-simulator` | The mobile demo target: offline Tauri mobile build (when toolchain exists) or web build runs the same simulator session. |
| Offline analysis (FFT, Auto EQ/TA) | `crates/zac009-analysis` | Reused as-is; already proposal-only/offline. |
| Desktop USB HID boundary | `crates/zac009-usb` (mock/`NoNativeBackend` only, `hidapi` feature is a stub) | **Desktop-only; do not port blindly.** Android USB host is a separate native adapter (§3.5). |
| CLI | `crates/zac009-cli` | Desktop/CI tool; mobile hosts do not embed it. |
| Tauri command bridge + DTOs + service | `apps/studio/src-tauri/src/{lib,commands,service,operations,dto*,mapping}.rs` (26 commands) | Reused as the mobile backend. `crate-type` already includes `cdylib`/`staticlib` for mobile linking; `register_commands` is runtime-generic (`tauri::test::mock_builder` in `apps/studio/src-tauri/tests/ipc_commands.rs` already proves a non-desktop runtime path). |
| React UI + typed client + draft store | `apps/studio/src/{App,main}.tsx`, `src/api/{client,types}.ts`, `src/studioDraftStore.tsx`, `src/components/*` (18 screen/section `.tsx` components plus the `analysis/` subpackage) | Reused as-is; P5-02 adapts layout/touch/lifecycle only (§3.4). Frontend already contains zero raw-protocol generation (`client.ts` is `invoke<T>` DTOs only) — the ADR-0005 boundary holds on mobile unchanged. |

**Future native adapter boundary (design, not code in P5-01):**

```text
React UI (apps/studio/src) ──typed DTOs──▶ Tauri commands (src-tauri, shared)
                                              │
                        StudioService (simulator today; real transport later)
                                              │
                              zac009-core Session<T: Transport>
                                              │
              ┌───────────────┬───────────────┼────────────────┐
        SimulatorTransport  (demo/offline)   Native adapter (future, gated):
        Tauri mobile host process             Android: Kotlin UsbManager/GATT via JNI
                                              (or Rust crate behind the same trait,
                                              platform APIs called from Kotlin/Swift shim)
                                              iOS: Swift CoreBluetooth/ExternalAccessory shim
```

Rules for that future adapter (from ADR-0001/0002, restated as acceptance
criteria for whoever builds it): (1) it implements the existing `Transport`
trait + `zac009-protocol` framing or its own *discovered* framing — it never
pretends raw HID frames are BLE/SPP frames; (2) no empty crates/plugins are
added in P5-01/P5-02 — a crate appears only with real implementation;
(3) platform permissions are requested narrowly at the adapter boundary
(§4.3), never via a broadened Tauri capability by default; (4) the frontend
surface does not change — new capabilities arrive as new typed commands
behind the same `StudioClient` shape, with contract goldens.

### 3.2 Lifecycle and safety — suspend/resume/disconnect/permission

Today there is **no** lifecycle handling (verified §1.5): the app assumes a
desktop window that stays foreground. Mobile breaks that assumption in four
ways, each of which must fail closed:

| Event | Hazard if unhandled | Required behavior (P5-02 design) |
|---|---|---|
| Background / suspend (app hidden, OS may freeze/kill) | A plan built before suspend is executed after resume against changed session state; in-flight `invoke()` promises resolve late and paint stale UI. | On suspend/background: **invalidate every pending plan + confirmation** (mark plans stale; clear typed confirmation text), cancel/ignore in-flight plan-build responses (request-token guard already exists in `ApplyFlow`/`RestoreFlow` — extend it to lifecycle), disable Execute until a fresh plan is built. Drafts may persist in memory (they are local-only, zero-write) but must never auto-stage/auto-plan on resume. |
| Foreground / resume | UI shows pre-suspend readouts as if live. | On resume: reload connection/overview state; if the session changed, surface `stale_plan`-class errors (already typed: `stale_plan`, `confirmation_mismatch`) and require re-planning. Never replay a queued execute. |
| Disconnect (transport loss; simulator: backend unreachable) | Timeout-after-send ambiguity converted to success; blind retry. | Existing core semantics already forbid this (`WriteUnknownAfterTimeout` write-recovery latch in `zac009-core` `session.rs`/`plan.rs`, no automatic retry — ADR-0002). Mobile adds: disconnect event → invalidate pending plans, freeze writes, banner state. Reconnect never replays; operator re-plans explicitly. |
| Permission denial (USB/Bluetooth/storage grant refused) | Adapter loops requesting, or UI dead-ends. | Denial is a terminal, explained state for that transport: simulator demo remains available; real-transport controls show the denial reason and the exact remedy (re-grant in system settings). No request loop, no fallback write path. |

**Where this belongs (concrete placement):**

- *Tauri/Rust side:* a single lifecycle-invalidating entry point on
  `StudioService` (e.g. `invalidate_pending_plans(reason)`) that drops/
  stales entries in the `plans` map and refuses subsequent executes with the
  existing stale-plan error shape. Called from the Tauri mobile lifecycle
  events (`RunEvent::Resumed`/`Suspended`-equivalents on mobile runtimes;
  window focus/blur on desktop) — wired in P5-02 behind the simulator demo,
  so the behavior is testable offline via the mock runtime.
- *Frontend side:* `visibilitychange` + window `focus`/`blur` (and
  `pagehide` where available) in `App.tsx`/the draft store: bump the
  plan-request token (invalidating in-flight responses), clear confirmation
  input state in `ApplyFlow`/`RestoreFlow`, and re-issue read-only loads on
  return. The existing `useEffect` focus/announce path in `App.tsx` is the
  hook point; no new store is needed.
- *Contract:* no new DTO fields are required for the simulator demo; if a
  real transport later needs a lifecycle event, it arrives as a typed event
  on the existing bridge, with goldens under `apps/studio/contracts/`.

**P5-02 tests for this section:** (a) plan built → simulated suspend →
execute attempted → `stale_plan`, zero writes; (b) confirmation typed →
blur/hide → confirmation cleared, Execute disabled; (c) in-flight plan
promise resolving after invalidation is ignored (token guard); (d) resume
reloads connection state and shows fresh badges; (e) permission-denied mock
transport → explained terminal state, simulator still usable. All offline,
mock/simulator only.

### 3.3 Mobile UX audit — inspected evidence

Method: read `apps/studio/src/styles.css` (3230 lines), `App.tsx`,
`index.html`, the capture scripts, and the committed screenshot inventory;
cross-checked against the Phase 3 review L1 finding
([phase-3-review.md](phase-3-review.md) §L1) rather than trusting it blindly.

#### 3.3.1 Breakpoints and shell

- Breakpoints in `styles.css` (3230 lines): `max-width: 980px` (×3: grid
  collapse at `styles.css:1309`, `1970`, `3127`), `860px` (shell reflow:
  sidebar → top wrapped nav, `styles.css:1323`), `720px` (×2: `2434`,
  `3143`), `560px` (×5: `1390`, `1992`, `2442`, `2599`, `3156`). `body { min-width: 320px }` (`styles.css:47`) — content
  below 320px would clip by design; P5-02 must verify 320px explicitly
  (today only 390px is captured).
- Viewport meta: `index.html` has `width=device-width, initial-scale=1.0`
  but **no `viewport-fit=cover`** — and `grep` confirms **no `safe-area`
  inset (`env(safe-area-inset-*)`) anywhere** in `styles.css`/`index.html`.
  On notched phones the sticky header (`.app-header { position: sticky }`,
  `styles.css:165`; the `.sidebar` itself is static — only `.sidebar-note`
  is sticky, `styles.css:346`, and it is hidden at ≤860px) will sit under
  the notch / home-indicator. **P5-02 change:** add `viewport-fit=cover` and
  `padding-left/right: env(safe-area-inset-*)` on header/nav/main shells.
- Vertical rhythm: `min-height: 100vh` on `body` and shell (`styles.css:48,159`)
  — on mobile browsers `100vh` includes the area behind the URL bar;
  prefer `100dvh` with `100vh` fallback in P5-02.

#### 3.3.2 Touch targets — mostly ≥44px, three residual gaps

Compliant today (`min-height: 44px`): `.nav-button` (`styles.css:259`, also
in the 860px block at `1369`), `.button` (`911`), `.select` (`979`),
`.text-input` (`995`), `.jump-link` (`2507`), `.analysis-tab` (`2707`), and
`.checkbox-label` rows in analysis contexts (`2877`, `2891`, `3119`). Note the Phase 3
review's "38px buttons / 40px nav" evidence is **stale** — P3-07 mobile
polish already raised these; current source is the authority.

Residual sub-44px interactive elements (P5-02 fixes, label-expansion preferred
over enlarging the glyph):

| Element | Evidence | Fix |
|---|---|---|
| Checkboxes `.checkbox-label input` 17×17 (base `.checkbox-label` has no `min-height` — only the analysis-context rows at `2877`/`2891`/`3119` do); `.disabled-field-grid input[type=checkbox]` 20×20 | `styles.css:2069` (input), `2057` (label), `1888` (disabled grid) | Keep glyph; guarantee the **label row** is ≥44px tall with spacing (`min-height` on `.checkbox-label`), verify tap area via test. |
| Radio `.stage-channel-label input[type=radio]` 17×17 | `styles.css:2383` | Same: full-row tap target on the card/label, not the 17px circle alone. |
| Small tags/pills are non-interactive text (`.table-tag` `1750`, `.routing-cell-tag` `1787`, `.trace-dir` `2556`; padding `1–2px`) | `styles.css:1754,1791,2559` (padding declarations) | No change needed **unless** any becomes a button in P5-02 — then it must meet 44px. Audit during P5-02 edits. |

#### 3.3.3 Tall pages and narrow-viewport scrolling (the main P5-02 UX debt)

Committed mobile captures (390px wide, full-page; re-measured in P5-01):

| Screen | Capture | Height |
|---|---|---|
| Overview | `mobile-overview.png` | **390×24100** |
| Restore result / confirm / stale-error | `mobile-restore-*.png` | 390×12350 / 10700 / 10500 |
| Analysis Auto TA acoustic proposal | `mobile-analysis-auto-ta-acoustic-proposal.png` | 390×9750 |
| Diagnostics | `mobile-diagnostics.png` | 390×8300 |
| Time Alignment / Verify / Apply result | `mobile-time-alignment.png` etc. | 390×8200 / 8800 / 7700 |

Overview renders status + H1–H10 channel cards + unsupported/limits + globals
(`apps/studio/src/components/OverviewScreen.tsx`, 808 lines) as one long
scroll. At 390px the user scrolls ~60 viewports to review all channels, and
the Presets work area (library → staged apply → confirm → result) sits below
likewise long sections. Secondary text is `0.72rem` in dozens of rules
(≈10px at the 14px mobile base) — legible but at the floor; chart axis labels
are fixed `12px` SVG text (`.peq-axis-label`, `styles.css:1635`), which shrinks
proportionally inside the `width:100%` SVG at 320px.

**P5-02 concrete changes (acceptance-testable):**

1. **Progressive disclosure on Overview:** channel cards behind per-channel
   expand/collapse (or a channel jump list) so the default mobile view is
   status + summary, one tap to any H1–H10 detail. Desktop keeps the full
   listing. `:focus-visible` + `aria-expanded` required; keyboard path tested.
2. **Sticky section jump:** on Presets/Diagnostics/Analysis mobile layouts,
   a compact sticky jump bar (sections already have `scroll-margin-top`
   anchors: `#preset-library`, `#staged-apply`, `#restore-flow`, `#compare`,
   `#diagnostics-trace`, `#channel-reader` — `styles.css:2531`) so the
   work area is ≤2 taps from the top at every width. Respect safe-area insets.
3. **320/360/390px verification:** capture + Vitest layout assertions at
   320, 360, 390 (today only 390 is captured; 320 is the CSS floor). No
   horizontal document overflow at any of the three; inner `overflow-x:auto`
   regions (next item) are the only sanctioned wide areas.
4. **Routing matrix overflow:** `.routing-matrix-table { min-width: 760px }`
   (`styles.css:1733`) inside `.table-scroll { overflow-x: auto }`
   (`styles.css:1691`), already wrapped in a labelled, focusable scroll
   region (`MixerScreen.tsx:262`, `role="region" tabIndex={0}`). P5-02:
   keep the scroll region (do **not** squeeze 10 output columns into 320px),
   add a visible scroll hint + sticky first column (`position: sticky` on
   the row header cell) so source labels survive horizontal scroll; verify
   keyboard scrolling still works. Same pattern for `.trace-table`
   (`min-width: 1200px`, `styles.css:2540`).
5. **Charts:** PEQ/Measurements SVGs already scale (`width:100%; height:auto`,
   `preserveAspectRatio="xMidYMid meet"`, `role="img"` + `<title>`/`<desc>` —
   good a11y baseline). At 320px the 20Hz–20kHz log axis compresses hard;
   P5-02: allow horizontal pan/zoom via the existing figure container
   (`overflow-x:auto` + `min-width` on the SVG at small widths) rather than
   shrinking labels below readability, and keep the text alternative
   (desc + adjacent numeric readouts) authoritative. No drag-to-edit chart
   interaction may be introduced without ≥44px targets and a keyboard equivalent.
6. **Reduced motion:** already handled (`@media (prefers-reduced-motion: reduce)`,
   `styles.css:509` — spinner animation off, transitions ~0). P5-02 must not
   regress it; add a test asserting the rule exists.
7. **Focus/keyboard/a11y:** skip link, `:focus-visible` outline, live-region
   view announcements, and focus-to-`<main>` on nav all exist and are tested
   (`App.tsx`, `accessibility.test.tsx`, axe 0 violations at r14). P5-02
   additions must keep axe at 0 and keep the focus/announce tests green;
   new disclosure/jump controls need `aria-expanded`/`aria-current` treatment
   matching the existing tab/nav patterns.

Honesty note on captures: the 54 PNGs are Xvfb-window captures via
`apps/studio/scripts/capture-screenshots.sh` (390px window, full-page height
scan) — i.e. **narrow-desktop-window evidence, not phone evidence**. They
prove layout at 390 CSS px; they do not prove WebView behavior, safe-area
behavior, or touch. P5-02 reporting must say exactly this.

### 3.4 Android USB host / OTG optional bridge (design boundary only)

The desktop USB path is `crates/zac009-usb` (offline boundary; production
backend is `NoNativeBackend` → `Unsupported`; the `hidapi` feature is a
dependency-free stub). **None of that may be assumed to work on a phone:**

- Desktop hidapi enumerates via OS HID stacks (hidraw/HIDAPI/IOHID);
  Android apps cannot use hidapi against USB HID devices the same way —
  Android exposes USB host mode per-device (`UsbManager`, runtime
  permission per device, interface claim/release lifecycle), and many
  Android builds restrict or omit HID interfaces from apps entirely.
- iOS has no general USB-HID app API at all (External Accessory / MFi
  territory) — a USB bridge is an Android-only option, and even there it is
  *optional* (the simulator demo needs no USB).

**Boundary for any future work (no code in P5-01/P5-02):** a Kotlin
`UsbManager` shim (permission request → device/interface claim → bulk/
interrupt transfers) behind the `zac009-usb` backend trait shape or a new
`Transport` impl, feeding the *same* `zac009-core` session. VID/PID defaults
(`0x0483:5750`, 64-byte reports, no report-ID) stay as hypotheses to verify
on Android — report-ID/endpoint conventions differ per OS and are
**UNVERIFIED** (see [phase-2-usb-adapter.md](phase-2-usb-adapter.md) §2).
Read-only/mock first; **H1/H2 remain unauthorized** — no USB code, probing,
or device access is authorized by P5-01 or implied by this section.

---

## 4. 5B Bluetooth discovery gate plan (read-only; separate; not executed here)

### 4.1 Repo evidence — what is actually known

| Claim | Evidence | Status |
|---|---|---|
| ATS2825 advertises audio name "dsp play" | Roadmap §9; ADR-0005 ("proves Bluetooth audio only") | Proves a Bluetooth **audio** function exists. Nothing more. |
| ATS2825 is a Bluetooth audio SoC on a separate audio path | Board inventory in `dsp-side-firmware-feasibility-report.md` ("ATS2825 \| Bluetooth audio SoC/module \| Đường âm thanh riêng") | Component role inferred from inventory; no control firmware is attributed to it. |
| STM32 firmware (`MLPH-EV1.03`) has no Bluetooth stack | `preset-analysis.md` §6.5: `flash_64k.bin` contains no Bluetooth stack/strings; no USB opcode reads BT state; only firmware-visible signals are mode→PB9 GPIO and the mode byte forwarded to the DSP peer over USART2 `09/r0`; `G0+2 bit1` is DSP-link peer status, **not** proven Bluetooth state | **Static, high confidence** (repo evidence). Also encoded in `test-all-modes.py::bluetooth_note()` (`usb_status_query_available: false`). |
| Any BLE GATT service, SPP/RFCOMM channel, vendor control UUID, UART-over-BT bridge, or phone-app protocol | **None found.** Repo-wide search (docs, Rust, Python, TS) returns only: the transport-trait doc anticipating future adapters, the CLI rejection test for `--transport bluetooth`, Auto-TA's `bluetooth_path` *latency-calibration* refusal flag, the diagnostics unsupported-list string (`messages.rs:32`), and an `evidence.rs` note warning **not** to name source values `0x02/0x04` as Bluetooth/RCA (`crates/zac009-core/src/evidence.rs:703`) | **No control-protocol evidence exists in this repo.** |

Consequence stated plainly: there is currently **no evidenced control
service to adapt to**. Anyone proposing BLE/SPP work first owes P5-03-grade
evidence, not an adapter.

### 4.2 Passive/read-only discovery plan (P5-03; owner approval required before any step)

Design only — **nothing below was executed in P5-01**, and step 2+ requires
explicit owner approval for the exact scope (adapter, device, location):

1. **Public-document review (no device needed):** ATS2825(A) public datasheets
   / reference designs / Actions Semiconductor module documentation; FCC
   filings and teardown reports for CARDA/ZULEX ALFINE units (grantee photos,
   internal photos often name the BT module + antenna + any UART wiring);
   vendor tooling/app listings (any official tuning app would imply a
   control channel — its absence is also evidence). Record exact sources,
   dates, and what each does/does not prove. Assess per profile:
   - *If BLE GATT existed:* service/characteristic UUIDs, read/notify/write
     properties, MTU/fragmentation. Android: `BluetoothGatt` (API 18+),
     runtime `BLUETOOTH_SCAN`/`CONNECT` permissions (API 31+); iOS:
     `CoreBluetooth` central role — both viable for GATT.
   - *If classic SPP/RFCOMM existed:* on Android, `BluetoothSocket` RFCOMM is
     available but undocumented-UUID pairing is fragile; on **iOS, SPP is
     not available to ordinary apps** (only via External Accessory/MFi) —
     an SPP-only device would be Android-only, an honest unsupported-platform
     outcome, not a defect.
   - *If vendor proprietary (non-BLE, non-SPP):* both platforms need the
     vendor's protocol spec; without it, stop (see decision rule).
2. **Authorized passive observation (only with owner approval):** adapter scan
   (`bluetoothctl`/`btmgmt` on Linux host, or Android `BluetoothLeScanner`)
   observing the *already-advertising* device's advertisement + any
   connectable GATT service list **without connecting, pairing, or writing**.
   Passive scan + service-list read is the ceiling for P5-03; no connection
   attempts that mutate pairing state, no writes, no firmware interaction.
3. **Mapping gate (only if step 1–2 find a control service):** framing, MTU,
   fragmentation/reassembly, response/ACK semantics, ordering, duplicate
   suppression, authentication/pairing requirements, coexistence with the
   Bluetooth *audio* link (shared ATS2825 radio ⇒ control traffic must not
   be assumed independent of audio streaming state). Compare against the USB
   protocol; **never assume raw HID frames forward over BLE/SPP**.

**Decision rule (binding):** if no control service/protocol evidence emerges
from steps 1–2, P5-03 reports the blocker and **stops — no nonfunctional
adapter is built** (roadmap §9). A mock-only adapter may be proposed only as
a separately-approved design exercise, clearly labelled as having no device
counterpart.

### 4.3 Gate status

**H3 (Bluetooth hardware) = NOT_REQUESTED.** No scan, connect, pair, write,
or firmware action was performed by P5-01. H1/H2 likewise remain
NOT_REQUESTED (§3.4). Any future step in §4.2 step 2+ needs its own explicit
owner approval for exact scope before execution.

---

## 5. P5-02 / P5-03 handoff

### 5.1 P5-02 — mobile offline UX/demo (frontend/mobile engineer)

Concrete task list (all offline; simulator/web target is the testable scope):

1. Safe-area + viewport-fit: `viewport-fit=cover`, `env(safe-area-inset-*)`
   padding on header/nav/main; `100dvh` shell height with `vh` fallback.
   *Files:* `apps/studio/index.html`, `apps/studio/src/styles.css`.
2. Lifecycle invalidation (§3.2): Rust `invalidate_pending_plans` + frontend
   `visibilitychange`/`pagehide`/focus wiring; clear confirmations; token-guard
   in-flight plans; reload reads on resume. *Files:*
   `src-tauri/src/{service,operations}.rs`, `src/App.tsx`,
   `src/studioDraftStore.tsx`, `src/components/{ApplyFlow,RestoreFlow}.tsx`.
3. Touch targets: ≥44px label rows for checkbox/radio groups (§3.3.2);
   audit any control P5-02 touches. *Files:* `styles.css`, editor components.
4. Tall-page disclosure: Overview channel expand/collapse + sticky section
   jump on Presets/Diagnostics/Analysis (§3.3.3 items 1–2). *Files:*
   `src/components/{OverviewScreen,PresetsScreen,DiagnosticsScreen,AnalysisScreen}.tsx`,
   `styles.css`.
5. Narrow widths + overflow: verify 320/360/390 (no document-level overflow);
   routing-matrix sticky first column + scroll hint; chart pan-on-small-width
   without label shrink (§3.3.3 items 3–5). *Files:* `styles.css`,
   `src/components/{MixerScreen,PEQScreen}.tsx`, `analysis/*`.
6. Tests: new Vitest suites for lifecycle invalidation (5 cases §3.2),
   disclosure keyboard/ARIA, 320px layout regression (jsdom width assertions
   are limited — pair with Xvfb captures at 320/360/390 via the existing
   capture scripts, extended); axe must stay 0; existing 186 FE +
   contract goldens must stay green. Screenshots labelled honestly as
   narrow-window captures, not phone captures.

**Acceptance:** simulator demo flows (connection → editors → plan →
confirm → execute → verify → restore; analysis proposals) completable
one-handed at 320px; no stale execution after suspend/resume; no claim of
Android/iOS builds (toolchain absent, §2).

### 5.2 P5-03 — Bluetooth read-only discovery (research/platform engineer)

1. Execute §4.2 step 1 (public docs/FCC): dated source log; per-profile
   Android/iOS API assessment for the *actual* profile found (or none).
2. If — and only if — a control service is evidenced **and** the owner
   approves the exact passive scope: §4.2 step 2 passive scan/service-list.
3. Apply the decision rule (§4.2): evidence → mapping-gate design (framing,
   MTU, coexistence); no evidence → blocker report + stop. No adapter code,
   no pairing manipulation, no writes under P5-03.

**Acceptance:** a dated evidence note (`phase-5-bluetooth-discovery.md` or
appendix) citing exact sources/files, an explicit profile verdict
(BLE GATT / SPP / vendor / none found), and gate status. "No control
protocol found" is a successful P5-03 outcome if evidenced.

### 5.3 Risks and explicitly unsupported/unverified items

- **Android/iOS native demo cannot yet be built or tested on this host**
  (no SDK/NDK/targets; no macOS/Xcode). Only the offline responsive
  web/simulator target (and Linux desktop) can be tested from here. Any
  future "mobile works" claim must name the actually-tested target.
- Android USB host bridge: unverified whether the device enumerates as a
  claimable USB HID interface from Android at all; permission UX per OEM.
- iOS: no USB-HID path for ordinary apps; SPP (if that were the profile)
  would be iOS-unsupported. BLE GATT would be the only cross-platform
  option — and no GATT service is currently evidenced.
- WebView variance: Tauri mobile uses platform WebViews (Android WebView /
  WKWebView) whose file-input, download, and safe-area behaviors differ from
  desktop WebKitGTK — untested until a real mobile build exists.
- Store publication/signing: out of scope by default (roadmap exit gate);
  no keystore/identity exists or may be committed.

### 5.4 Phase 5 exit gate (restated from roadmap §9)

> Mobile simulator/demo works on actually tested targets; real Bluetooth
> integration only when protocol and validation gates pass; report
> unsupported platforms/profile restrictions honestly. No store publication
> by default.

P5-04 (independent review, `phase-5-review.md`) judges P5-02/P5-03 evidence
against this gate — including confirming that no nonfunctional adapter was
built and no untested-target claim slipped into docs/UI copy.

---

## Appendix A — Verification performed by P5-01

- File inspection (not prior-report trust): roadmap §9, ADR-0001/0002/0005,
  `task-board.md` Phase-5 rows, `apps/studio/package.json`,
  `src-tauri/{Cargo.toml,tauri.conf.json,capabilities/default.json,src/lib.rs,src/service.rs,src/operations.rs}`,
  `src/{App,main}.tsx`, `src/api/client.ts`, `src/styles.css` (breakpoints,
  targets, sticky, reduced-motion, safe-area absence), `index.html`,
  capture scripts, screenshot inventory (54 PNGs, dimensions re-read),
  `crates/zac009-transport/src/lib.rs`, `crates/zac009-usb` boundary,
  Phase 3 review L1, `preset-analysis.md` §6.5, `test-all-modes.py`
  Bluetooth note, DSP feasibility inventory.
- Read-only toolchain probes (§2.1) — outputs summarized verbatim; nothing
  installed, no network use.
- `cargo test --workspace` re-run: **exit 0** (all suites `ok`).
- Repo-wide Bluetooth/mobile searches (§1.5, §4.1) — commands and negative
  results recorded above.
- Not run (by scope): FE tests/`npm ci` (no `node_modules`, installs
  forbidden here), Python suite, Tauri binary build, screenshot captures,
  any mobile build, any Bluetooth/device action.
- `git diff --check` clean; only this document and the P5-01 task-board row
  changed; `.scratch/` temp files removed before commit.
- Re-verification pass (2026-12-29T17:27:50+07:00 host local, on top of
  `0cf6bc3`; code/config unchanged since `0d6c7c9`): every §2.1 probe
  reproduced verbatim (JDK 17.0.21.1 present, `JAVA_HOME`/`ANDROID_*`
  unset; `~/Android/Sdk`, `/opt/android-sdk`, `/usr/lib/android-sdk`
  absent; `sdkmanager`/`gradle`/`adb`/`xcodebuild`/`xcrun`/`swift` not
  found; Linux `x86_64` host; `cargo`/`rustc 1.100.1` via `~/.cargo/bin`
  with only `x86_64-unknown-linux-gnu` + `x86_64-pc-windows-gnu` targets;
  `node v22.23.4`/`npm 10.9.9`, no `node_modules`). `cargo test --workspace`
  re-run offline with `CARGO_TARGET_DIR` under `.scratch/`: **exit 0,
  354 passed / 0 failed across 54 result lines** (sum reproduced here,
  replacing the earlier truncated-tail citation). Source re-counts that
  corrected citations above: 26 `#[tauri::command]`s (all in `commands.rs`,
  registered at `lib.rs:53`); capability `core:default` only; breakpoints
  980px ×3 / 860px ×1 / 720px ×2 / 560px ×5; 18 component `.tsx` files +
  `analysis/`; 21 FE test files / 187 `it(`/`test(` occurrences; 54
  screenshots (29 desktop / 25 mobile, dimensions re-read: Overview
  390×24100); plans in `ReadyState` under `StudioService.inner:
  Mutex<Inner>` (`service.rs:64,89`); `WriteUnknownAfterTimeout` latch;
  lifecycle greps empty. Citation fixes in this pass: command-file
  attribution, sticky-header selector (`.sidebar` is static; only
  `.sidebar-note` is sticky), `.checkbox-label` base-row `min-height`
  nuance, `.peq-axis-label` line (1635), and the `messages.rs:32`
  diagnostics string added to both Bluetooth inventories. No other scope
  changed; `.scratch/` cargo target removed before commit.
- Independent re-verification (2026-12-29T17:14+07:00, on top of the first
  P5-01 commit, HEAD `3d3b20e`): toolchain probes in §2.1 reproduced verbatim
  (`JAVA_HOME`/`ANDROID_*` unset; `sdkmanager`/`gradle`/`adb`/Xcode absent;
  `cargo`/`rustc 1.100.1` with only `x86_64-unknown-linux-gnu` +
  `x86_64-pc-windows-gnu` targets once `~/.cargo/bin` is on `PATH`; no
  `node_modules`); §1.2/§1.4/§3.1/§3.2/§3.3 breakpoint, test-inventory,
  component-count, `Mutex<Inner>`, and `WriteUnknownAfterTimeout` figures
  re-counted against source and corrected above; all markdown links resolve;
  `git diff --check 0d6c7c9..HEAD` clean. No other scope changed.
