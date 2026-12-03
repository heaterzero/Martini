# Reference projects

Foxhound Unified studies these projects for future development. A reference is never merged as a whole. Individual mechanisms are compared with ours, and only those that are independently useful, properly licensed and measured are adopted (rules below).

**Our own tree breaks rule 1 today.** `crates/victory-loader/src/console_insn.rs` and `console_insn_decode.rs` contain code copied from an XCL revision licensed GPL-2.0-only (every candidate commit declares it; `console_insn.rs:5-6` says "Ported from XCL"). GPL-2.0-only code does not combine with this project's GPL-3.0-or-later licence.
- When the copy was made is not established. The window (2026-11-23T21:22:21Z to 2026-11-27T19:49:25Z) includes about eight hours after XCL's relicense commit `06f90c19` (2026-11-27T11:55:49Z). The lines are treated as GPL-2.0-only until this is settled.
- The code is under remediation on branch `licensing/xcl-remediation`.
- Releases that contain these files are not to be distributed publicly until this is resolved (`CLAUDE.md:84-85`).
- Details, affected releases and options: `docs/reference-darner.md`, "Findings about our own tree", item 1. The full provenance record is the XCL provenance report, prepared for `docs/licensing/xcl-provenance.md` on `licensing/xcl-remediation` (not yet committed).

README.md "Credits" is not yet a reliable record of the code in the tree. It says of XCL that "no code of it is here" (`README.md:591-592`), which is wrong. Do not cite it as authoritative until it is corrected.

| Project | Licence | Relationship | Notes |
|---|---|---|---|
| **Darner** (https://codefloe.com/TrustNo1/Darner), snapshot `Darner-main.zip` of 2026-12-02. The revision of the snapshot is not recorded here (not established); check the zip comment, for example `unzip -z Darner-main.zip`, which for git-archive zips holds the commit ID. Darner's history was restarted on 2026-12-01 (Darner `CREDITS.md:3-5`). | GPL-3.0-or-later. Its `LICENSE` is identical to ours. | Darner says it moved onto `readmet3xt-lab/foxhound` commit `02fc18a` on 2026-11-26 (Darner `README.md:2083-2087`). Our local history (root `e736ab1`, 2026-12-02) does not contain `02fc18a`, so the common ancestor is not established here. Our README names `readmet3xt-lab/foxhound` as this project's own repository (`README.md:11, 18, 76`). | Comparison and candidates: `docs/reference-darner.md`. Contributors: Darner's `CREDITS.md` (about 440 names). Darner carries a copy of the same XCL-derived code: its `console_insn_decode.rs` is identical to ours, and its `console_insn.rs` keeps the "Ported from XCL" header. Its README still calls that code GPL-2.0-only and plans to replace or remove it (Darner `README.md:2260-2264`). It must never be imported. |

## Rules for adopting anything from a reference project

1. **Licence first.**
   - Only code under a licence compatible with GPL-3.0-or-later is copied.
   - GPL-2.0-only code is never copied. This includes XCL-derived code: XCL was GPL-2.0-only until 2026-11-27, and whether its relicense covers code by its other contributors is not established.
   - MIT code may be copied with its copyright and permission notice.
   - Code marked "GPL-3.0" without "-or-later" is copied only after confirming which licence it is under. Otherwise it is reimplemented.
2. **Attribution.** A ported or adapted file starts with a header with four parts:
   - the source path and snapshot;
   - the authors (the project's contributors list where no individual author is recorded);
   - **every upstream author, copyright and licence notice that the reference project records for that code, carried forward unchanged**;
   - a dated list of modifications (GPL-3.0 section 5a).

   ```
   // SPDX-License-Identifier: GPL-3.0-or-later   (for example "GPL-3.0-or-later AND MIT" if MIT parts are included)
   // Adapted from Darner, crates/<crate>/src/<path> (https://codefloe.com/TrustNo1/Darner,
   // snapshot Darner-main.zip of 2026-12-02), by the Darner contributors listed in its CREDITS.md.
   // Darner records this code as derived from: <project>, <revision>, <author or copyright line>,
   // <licence>  (one line per upstream source, as Darner gives it; notices reproduced unchanged)
   // Modified for Foxhound Unified on <date>: <one line per change>.
   ```

   Upstream sources Darner records for code covered by `docs/reference-darner.md`:

   | Upstream source | Where Darner records it | Licence as recorded | What it covers |
   |---|---|---|---|
   | skornuta, `skornuta/victory-memory-stack` `57fb136` ("memory stack by skornuta"). Repository location: not recorded by Darner. | Darner `crates/darner-gpu/src/host.rs:2922-2923, 3951-3953`; `descriptor/host.rs:1437-1438` and others | "GPL-3.0" (confirm "-or-later" before copying; rule 1) | Low-water trimming of spare pools, allocator trim (candidate 1) |
   | Mandy pull request #2567, revision `cb947eac0d1b46ac8a5938d06a17fe7bd95cfe12` (https://github.com/ProjectLeonida/mandy/pull/2567). Darner records: "Implementation and review were AI-assisted with Codex" (Darner `docs/bcpack.md:40`). | Darner `docs/bcpack.md:37-40` | GPL-3.0-or-later | BCPack lane scheduler, BC2 reconstruction, the 1,076 synthetic golden cases (candidate 5) |
   | Xbox2Windows pull request #3293 (https://github.com/R0Y00/Xbox2Windows/pull/3293, Darner `docs/bcpack.md:43`), revision `d049001ab9a906588f47868277b77e9a00e27053`, "Copyright (c) 2026 Xbox2Windows contributors" | Darner `docs/bcpack-third-party.md:3-32`; `crates/darner-formats/src/bcpack_bc2_tables.rs:1-3` | MIT (keep the copyright and permission notice; `LICENSE-MIT` is an allowed file name under our `xtask/src/policy.rs:27`) | BC2 constants and reconstruction (candidate 5) |
   | Microsoft `silicon-rans` (https://github.com/microsoft/silicon-rans, Darner `docs/bcpack-third-party.md:37`), `mdu_minirans.v`, revision `2f6827d`, "Copyright (c) Microsoft Corporation." | Darner `docs/bcpack-third-party.md:6-7, 34-41` | MIT (keep the copyright and permission notice) | The per-lane scheduling algorithm, which reached Darner through Xbox2Windows and Mandy (candidate 5) |

   A function adapted inside an existing file carries the same text as a comment at the function. Each import is also listed in README.md "Credits" and named in its commit message. A mechanism that is only reimplemented from an idea gets a credit in the commit message and in `docs/reference-darner.md`, naming the upstream author as well as Darner where Darner records one.
3. **One mechanism at a time**, behind a `VICTORY_*` switch. A runtime-only switch also goes into the launcher's `NotOfShaders` list, the `FurtherSwitches` validation and `tests/FurtherSwitchTests.cs` (`CLAUDE.md:80`). The old behaviour is kept for A/B testing.
4. **Regression tests and a controlled A/B benchmark** (ROADMAP.md protocol) before it becomes a default.
5. **Our fixes, diagnostics, configuration and rendering correctness are kept.** Nothing that weakens synchronisation or rendering is adopted to gain speed.
6. **Assets.** Test data from a reference project follows `docs/asset-policy.md`. That policy allows only "synthetic test data generated by our own code" (`docs/asset-policy.md:24`) and one stated exception, the BCPack format tables (`docs/asset-policy.md:26-35`). Data produced with a console SDK or from game files therefore needs the owner to change the policy before it is added, not just a decision. One example is Darner's BCPack goldens: their expected hashes are GDK decoder output, and 126 of the inputs are GDK compressor output.

## Architectural reference inventory (added 2026-12-03; not yet evaluated)

Long-term references, each assigned to the release whose problem it bears on. None has been evaluated yet; nothing is imported. Each evaluation must state architectural advantages over our existing code, licence compatibility (checked on the exact files, at an exact commit), dependencies (no `Cargo.lock` change without review), implementation risks and the measurable benefit, and prefer proven general techniques over workarounds. No subsystem is imported unless it is shown to improve on ours. Licences below are as each project publishes them and must be re-verified at evaluation time.

| Project | Published licence | Release | What to study |
|---|---|---|---|
| [microsoft/D3D12TranslationLayer](https://github.com/microsoft/D3D12TranslationLayer) | MIT | 0.10.6.3 / 0.10.6.4 | A production translation layer onto D3D12: resource-state tracking, residency management, upload rings, batched submission and its threading model. |
| [GPUOpen D3D12MemoryAllocator](https://github.com/GPUOpen-LibrariesAndSDKs/D3D12MemoryAllocator) | MIT | 0.10.6.3 | Pooling and placed-resource suballocation, budget queries, defragmentation: allocation churn and MakeResident cost. |
| [Traverse-Research/gpu-allocator](https://github.com/Traverse-Research/gpu-allocator) | MIT or Apache-2.0 | 0.10.6.3 | A Rust allocator for D3D12/Vulkan; compare with our pools before any dependency is considered. |
| [HansKristian-Work/vkd3d-proton](https://github.com/HansKristian-Work/vkd3d-proton) | LGPL-2.1-or-later | 0.10.6.4 / 0.10.6.5 | D3D12 semantics on another API: descriptor management, pipeline caching, fence/timeline semantics. Copying LGPL code into this GPL-3.0-or-later project needs care; study the design first. |
| [gfx-rs/wgpu](https://github.com/gfx-rs/wgpu) | MIT or Apache-2.0 | 0.10.6.4 / 0.10.6.6 | Rust D3D12 backend architecture: resource tracking, barrier generation, staging; naga's subgroup handling. |
| [microsoft/DirectXShaderCompiler](https://github.com/microsoft/DirectXShaderCompiler) | University of Illinois/NCSA (LLVM) | 0.10.6.5 / 0.10.6.6 | DXIL validation in tests, wave-intrinsic semantics, SM 6.6 `WaveSize` for the wave64 lowering question. |
| [microsoft/DirectStorage](https://github.com/microsoft/DirectStorage) | Samples MIT; runtime under Microsoft's licence | 0.10.6.3 / 0.10.6.4 | Queue, status-array and fence completion semantics for our DirectStorage HLE; GPU decompression design (BCPack is not covered). |
| [GPUOpen-Effects/FidelityFX](https://github.com/GPUOpen-Effects/FidelityFX) | MIT | 0.10.6.5 / 0.10.6.6 | Reflection and denoiser techniques (for the reflection stand-in), temporal-history handling, FSR integration semantics. |
| [baldurk/renderdoc](https://github.com/baldurk/renderdoc) | MIT | 0.10.6.3 onward (tooling) | Frame capture and inspection for the rendering regression harness and 0.10.6.5 captures; a validation tool, not code to import. |
| [Mesa](https://gitlab.freedesktop.org/mesa/mesa) | MIT for most of the tree (some parts differ) | 0.10.6.5 / 0.10.6.6 | RADV/ACO GFX10 ISA semantics, wave32/wave64 handling and NIR subgroup lowering, as a correctness reference for our wave64 lowering; addrlib is already credited. |
