# Consolidated source audit — working ledger

Baseline: Signature commit `3d7e28e2a90dc32a83bdb367861f51d756a03348`. The recursive repository tree contained 1,629 entries (files and directories, including vendored assets and stock shader fixtures). An inventory is not a complete source review. This branch stages fixes without issuing a portable release for each change.

## Initial confirmed findings

| ID | Area and evidence | Repair staged | Validation |
| --- | --- | --- | --- |
| A01 | `launcher/src/pages/play.ts`: observer ran even when `updateFrameMetrics` rejected a log record, counting stale values as fresh pressure or frame evidence. | Gate observations on a successful parse; require memory summary rather than arbitrary memory text. | Integration regression added; CI pending. |
| A02 | `launcher/src/preparation.ts`: completion checked paths but not current tracked shader settings; a missing summary could still auto-launch. | Require matching preparation inputs and a complete current summary, consume auto-play request on rejection; allow manual launch. | Regression for changed effects/mode, progress-only, absent summary and all-cached success added; CI pending. |
| A03 | `launcher/src/actionbar.ts`, `shell.ts`: launch UI omitted the mod-operation lock enforced by launch execution and the preparation control did not own its path guard. | Align launch/footer/process button guards with operation and import locks; recheck after pending writes. | Footer regression added; CI pending. |
| A04 | `tools/Benchmark.mjs`: textual path dedup could count hardlinks or symlinks as independent benchmark sessions. | Resolve canonical path and use available filesystem identity plus session index. | Hardlink regression added; CI pending. |

## Executable branding — mandatory release gate

The Signature Windows archive still contains `vodka.exe` and `vodka-launcher.exe`. This is confirmed by the packager's copy destinations and the user's extracted archive. The consolidated candidate must ship `martini.exe` and `martini-launcher.exe` instead, not merely rename the outer ZIP or add duplicate executable copies.

Initial migration support is staged: fresh discovery prefers Martini in each searched installation; an existing selected VODKA/custom runner remains intact; a missing old runner can recover to a Martini sibling; the new launcher filename is rejected as a core executable. Rust regression coverage is added. This is a prerequisite, not completion of the rename.

Before changing the archive names, audit and update the following together:

- Windows packaging copy destinations, strict root inventory, executable build-ID verifier, packaging fixture tests and artifact checks.
- Updater allowlist, package pair recognition, transactional installation, restart target, rollback to old packages and collision handling (reject mixed or duplicate executable pairs; do not remove unrelated user files).
- Windows discovery, installer and shortcut targets, driver application-profile association, process detection, runtime/mod scripts and portable markers. Keep compatibility-sensitive build IDs and environment variables unless independently validated.
- Linux compatibility packaging and inherited helpers: retain or migrate their private legacy naming contract independently; do not claim native Linux support.
- Test a fresh install, missing legacy core, existing explicitly selected core, custom paths, upgrades, rollback and a failed update, preserving saves, settings, mods, bindings and caches. Verify exact names and paired build identity in the final ZIP.

No change to the already verified v0.3.0 artifact. Final packaging rename remains open until those checks pass.

## Signature visual and motion acceptance

Tester feedback: the compiled v0.3.0 launcher still feels like VODKA and its motion is not perceptible. The first pass reused the inherited shell geometry; its 140 ms / 3 px transitions were intentionally subtle and could be disabled by accessibility/visibility rules. CI passing did not validate appearance.

Revised source stages a single logo/title region across the full title bar, distinct rail, readiness chips, bordered graphics surface, aligned controls and more visible 260 ms page transitions, startup logo/rail reveal and menu/drawer motion. Full/Reduced/Off and system reduced-motion handling remain; gameplay suspends motion including Web Animations. This is not a claim that the new compiled launcher has been visually approved.

Release gate: actual compiled Windows screenshots and interaction recordings of all six pages, first-run/ready/error screens, Full/Reduced/Off and Windows accessibility settings at supported window sizes and DPI. Check both executable icons, taskbar/window identity and packaged names; preserve proper VODKA attribution but eliminate unintentional upstream branding. No mockup or passing unit test substitutes for actual launcher review.

## Launcher repair iteration

Audit run 49553844212 found six frontend regressions after the layout change: one branding assertion still expected the old sidebar wordmark, and five navigation test fixtures did not supply the new animation dependency. Update the assertions to check the new title bar and a single visible logo; explicitly verify navigation transitions run only when changing tabs. No test removed.

Extend the shared panel treatment to System, Saves, Mods, Settings and Logs; provide an immediate animation preview when changing the motion setting. Preserve all existing page behavior and accessibility options.

Shader integrity investigation: the source-derived release list contains 181 root files and one guarded NVIDIA variant, exactly matching the verified stock pack. The source-pinned aggregate SHA-256 also matches the CI stock verifier. The tester's installed bytes and selected core folder have not been inspected, so a false-positive warning is not yet proven. Generate diagnostic-only per-file hashes from the verified stock files, trust them only when their aggregate equals the existing pinned digest, and report the actual checked directory and up to five affected filenames. Keep integrity errors and never automatically remove altered shipped shaders. Add enabled tests covering the exact stock pack, missing promoted sidecar restoration and corrupted bytes; run the full Rust launcher tests during audit CI. Do not change any shader binary.

## Backup path regression

Run 49557093484 passed all 190 frontend tests, 304 enabled Rust launcher tests (7 ignored), and all 182 stock shader replacements. The offline tooling step failed two backup tests on the Windows runner's short-name TEMP path (`RUNNER~1`); 44 of 46 tests passed. The prior canonical-path string comparison mistook a normal Windows 8.3 alias for a link.

Stage a Windows-only normalization of the profile root after inspecting all ancestors for links and directory type, recheck after normalization, preserve strict checks for descendants and reject external save roots. Accept the exact configured local save/binding paths in either validated root spelling. Include a parent-junction rejection regression, preserve existing nested-link and external-path tests, and recognize Martini process names in the backup CLI guard. These changes do not imply resistance to arbitrary concurrent filesystem manipulation. The fresh Windows audit run is required to verify the short-path case.

## Runtime fixture exit status

Run 49558252264 passed all 190 frontend tests, 304 Rust launcher tests (7 ignored), 182 stock replacements, and 48/48 offline tooling tests, including the Windows profile path regressions. Both packaging and runtime installer fixtures printed their success messages. The final combined CI step nevertheless exited 1. The runtime fixture intentionally invokes malformed component arguments in a child PowerShell process; the last expected failure left a nonzero native exit code for the Actions PowerShell wrapper to propagate.

Capture each child exit code, fail if absent or inconsistent with the expected outcome, and clear it only after a negative test has successfully matched the required error and verified that no component was processed. Assert that the final negative test leaves zero exit status. Split packaging and installer fixtures into independently reported steps. No production installer behavior or failure assertion is relaxed. Confirm on a fresh Windows audit run.

## Windows distribution identity

The initial merged launcher build (run 49663194847, source ffb28cb) passed full Windows CI but still exported the original executable names. Keep internal build and historical upstream updater contracts intact; the fork disables that updater. The public Windows export now rewrites the exact two root ZIP names to martini.exe and martini-launcher.exe, checks every member's unchanged bytes, regenerates the archive checksum and verifies the final extracted pair against the commit build ID. Inherited Wine wrapper scripts discover either core name; native Linux publication is still unsupported. The notification-only Martini release checker accepts a recognized alpha tag that is marked Latest without changing its semantic version. Preserve the existing public tag and binary assets. Fresh CI, actual executable icon/taskbar metadata and hand-tested migration remain required. Existing explicitly selected legacy/custom cores and upstream attribution are intentionally preserved.

## Review coverage and remaining tasks

| Subsystem | Initial review | Remaining checks |
| --- | --- | --- |
| Launcher TS/CSS | Targeted review of shell, action bar, motion, preparation, logs/metrics, settings persistence, paths and mods. | Full page/dialog/keyboard/RTL/high-DPI review; pending path/write races, bootstrap failure paths, dependency/update contracts, focus, visual parity, executable names. |
| Tauri/Rust launcher | Targeted review of launch planning, shader preparation outcome, runner, Windows paths and environment setup. | Audit all commands, path confinement, updater archive extraction and rollback, config transactions, save import/backup and mods lifetimes. |
| GPU/runtime | Targeted review of residency, copy planner, frame clock and report sorting. No new runtime defect is asserted from this sampling. | Read all first-party GPU/HLE/loader/shader/pipeline/game/core modules; inspect unsafe contracts, queue ordering, resource lifetime, device removal, feature toggles, cache invalidation, format limits and error propagation. |
| Diagnostics and tooling | Targeted review of benchmark, calibration and backup helpers. | Review frame report parser, replay and visual tools, script failure modes and log privacy; verify native vs presented metrics. |
| CI and release | Prior two failures fixed in Signature; current baseline still requires verification through CI. | Run all applicable tests, static checks, package identity checks and update/migration scenarios. |
| Dependencies and shaders | Inventory only. | Review dependency/security notices and exact stock shader provenance; do not edit verified replacements without a separately justified test. |

## Hardware validation gates

The supplied Series X snapshots show 99–100% GPU load, 20–30 instantaneous FPS, 11.3–11.6 GB VRAM and varying frame-time tails at 1968×1104 internal / 2560×1440 output. These are different scenes, not controlled comparisons. Prioritize GPU profiling and pacing, not unmeasured CPU or memory optimizations. Capture identical routes with FG off/on, RR/NR/Frame Warp combinations, camera motion, nighttime water, transitions, shader cold/warm cache and repeat runs on 8 GB and 16 GB hardware. Do not infer a universal FPS gain.

## Workflow

1. Finish source inventory and classify each finding as confirmed, suspected or hardware-only.
2. Repair confirmed findings with focused tests in this branch, using isolated commits for bisectability.
3. Run test-only checks and review each remaining risk; no portable build per fix.
4. Integrate the complete milestone into one versioned candidate and run full Windows packaging once; repeat only when a gate fails.
5. Obtain hands-on validation, then publish a verified archive if approved.

Do not describe this initial pass as a complete audit. No final portable build or GPU validation has been performed for this branch.
