# Foxhound Unified 0.9.4 — diagnostics and controlled optimization preview

Base: 0.9.3 scheduling source. Source only; no game files, shaders or executables included. Preserve the working 0.9.2/0.9.3 installation and saves. This build does not claim higher FPS or a completed renderer rewrite.

## Build and run

From the extracted source directory on Windows (Rustup, MSVC and Windows SDK required):

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1 -OpenOutput
```

Output: `target\unified-0.9.4-diagnostics`. After a successful build, the optional switch opens this exact folder. Close running launcher/runtime processes, then copy both executables into a separate copy of the working installation; retain its supporting DLLs. Confirm launcher version 0.9.4.0 in the log and preserve the prior build. A separate launcher-0.9.4.ini is used; imports only paths/profile/shortcut settings from 0.9.3, not experimental settings.

## Evidence

In the 0.9.3 log, all 69 emitted warnings of missing GPU address mappings report 0xb53a30000, with made=0 in every case. The prior three full logs examined contained no such warning. The message is rate limited, so 69 is the number of emitted warnings, not a count of shader accesses. It does not establish that the worker scheduler caused the invalid pointer, or that the address is title-owned. No blindly mapped address, expanded bounds, or increased fault budget is introduced.

The latest 0.9.3 header also showed Recovery had overridden HELPER_PRIORITY, TEXTURE_NO_WAIT and WC_NO_BACK to 0 while quantum 2 and six workers were active. The 0.9.2 adjusted run had these three shortcuts on, eight workers, and both reuse switches off. Workload also differed. This is not a controlled comparison.

## Changes

- Launcher: show manual-versus-effective switch differences in a prelaunch confirmation (or startup log for --prepare), record them in run logs, and record the effective preset plus separate shader translation and pipeline preparation statuses. Recovery still locks the same safety switches. Default quantum 0; reuse switches default off pending isolated A/B tests. New runtime switches are excluded from the launcher's shader preparation stamp. Note: Skip is enabled during pipeline warm-up, not the earlier shader translation scan. The cache stamp is conservative and includes executable metadata, so a new build may run another scan.
- Memory: classify reported missing pages by already mapped, capped, outside supported address bounds, apparently uncommitted, apparently untracked, or other mapping failure. The commitment query is a diagnostic observation and can race with title allocation. Preserve existing mapping policy and retries. Explicitly journal a cleared directory entry when a packed structure is retired, including when retirement occurs during an existing submission write-watch snapshot (the existing place() path already journals new entries). No lost accesses are retroactively repaired; the observed bad pointer remains unresolved.
- Translation scheduling: quantum 0 retains original drain policy. With a positive quantum and smart yield enabled, keep translating when no other recording is waiting, avoiding needless requeue/clone/notification. With a competing recording, retain bounded FIFO handoff and exclusive ownership. Disable with VICTORY_THIN_SMART_YIELD=0 to compare old 0.9.3 behavior.
- Readback: compact sorted range unions in place (same bounds, order and merge semantics), and group non-carded readback declarations by actual Arc pointer while retaining first-seen order. This reduces CPU allocation/search overhead, not actual GPU transfers. No ranges or fence operations are removed. Existing VICTORY_LAND_SKIP remains off unless explicitly configured.
- Descriptors: skip creating synchronization jobs entirely beyond the host-backed descriptor range, and clip the final range to that boundary; original record bounds remain. The prior 0.9.3 additional root-constant overflow check is opt-in for regression isolation (VICTORY_ROOT_INDEX_REMAP=1). Existing CBV/static remapping and refusal paths remain active. This does NOT solve arbitrary GPU-computed bindless descriptor indices or raise the physical heap cap. The rollback may preserve the prior clamped/null-slot behavior rather than correct overflowed root indices.
- Shaders: repair an actual cache-key omission: the 0.9.3 VICTORY_WAVE_THREADED_RETRY setting was not present in shader_cache.rs despite release notes. It now is. This prevents one policy serving translations cached for the other. Because shader_cache.rs is fingerprinted by build.rs, this version changes the translator cache identity, even with retry disabled. Allow the translation scan and pipeline preparation to complete at least once for this new build before benchmarking. Actual wave64 lowering is unchanged from 0.9.3; the two unsupported compute programs cannot be declared fixed without their actual bytecode and GPU validation. Do not force half-wave approximations or remove bounds checks.

## First test

Select Recovery, Series S, 1080p, 12 GiB, DLSS/FG off, all textures, release, full logs. Leave Further switches empty for a correctness-first comparison; allow shader and pipeline preparation to complete, then repeat the same route. Compare to 0.9.3 with identical settings, eight workers, quantum 0. This is intentionally different from the faster but less conservative adjusted 0.9.2 profile. To compare that configuration use Foxhound (not Recovery), explicitly set the same three shortcuts as that run and watch for missing assets/incorrect writes. Do not test the new scheduler and shader compiler policy together.

Default runtime switches (each can be independently rolled back):

```
VICTORY_JOIN_RANGES_IN_PLACE=1
VICTORY_RELAY_INDEX_RANGES=1
VICTORY_DESCRIPTOR_CLIP_SYNC=1
VICTORY_THIN_SMART_YIELD=1
VICTORY_ROOT_INDEX_REMAP=0
VICTORY_THIN_QUANTUM=0
VICTORY_REUSE_BATCH_VECS=0
VICTORY_REUSE_DESCRIPTOR_SCRATCH=0
```

Try quantum 2 with eight workers only after baseline; then change threads to six separately. For root overflow diagnostics try ROOT_INDEX_REMAP=1 in a separate run. For the wave64 experiment use WAVE_THREADED_RETRY=1, WAVE_LOCAL=idiom and WAVE_WHY=1, and complete preparation. Report prepare.log as well as runtime log.

## Validation limits

The source was statically reviewed and the range compaction, clipped descriptor-record bounds, and pointer-index grouping were checked against model equivalents in Python. These are not compiled Rust tests or D3D12 tests. The Rust regression test in host.rs was added but not run. No Rust/MSVC/.NET compiler or Windows GPU environment is available here. Shader success, FPS gains, directory synchronization and scheduler correctness on the GPU remain unverified. In particular the mapping warning's root cause, genuine GPU readback volume reduction, arbitrary descriptor indirection, and new exact wave64 lowering remain open engineering tasks.
