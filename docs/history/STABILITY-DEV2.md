# VODKA 0.7.1 · Stability Dev 2

This is a source development candidate based on the supplied Astra stability fork at d310e3456f8a29b4cc4d8f10634d3a9ebe5fd0a0. The original VODKA frontend, layout, CSS, launcher tabs, mod tools, game paths and runtime installer are retained. No game files or Windows binaries are included.

## Native controls

- Settings → Graphics → Recommended stability settings: explicitly applies a conservative launch preset based on detected VRAM and logical cores. Below 11 GiB, it chooses Series S; at 8 logical cores or fewer, it chooses one background shader worker, otherwise Auto. It uses Streaming, independent history/memory protection and Full preparation. It clears manual card, stream and retained-mip budgets and mip bias. Other preferences are preserved; frame generation, RR, resolution, mods, controls and settings.ini are not rewritten. No benchmark-driven autotuning is claimed. An unknown hardware report disables this button.
- Settings → Upscaling & Frame Gen → Temporal history protection: Auto inherits the original profile; On enables camera-cut and output-resize resets without forcing softer sampler bias; Off disables the fork heuristics, not title-requested resets. Invalid direction vectors reset history with protection enabled. This is not full FG recovery.
- Settings → Upscaling & Frame Gen → Ray Reconstruction guide age: exposes the existing upstream `LARP_RR_FRESH_FRAMES` policy (1, 2, 4, or Auto). Shorter limits may reduce stale guides but increase DLSS SR fallback. No water-shader fix is claimed.
- Settings → Advanced → VRAM recovery protection: independent Auto/On/Off. In Dev 2 the extra margin alone can hold recovery for at most 900 held title frames per recovery attempt, then the ordinary calm interval applies. Actual refusals or persistent pool/card pressure still prevent recovery. The threshold is experimental and not hardware measured.
- Settings → Advanced → Frame timing capture and GPU and CPU timing capture: existing diagnostics routed to the launcher log. Use separately from normal play; diagnostic logging may affect timing. Off leaves explicitly inherited diagnostic environment overrides intact.
- Existing Mods page: enable/disable native mods, inventory, custom directory, and existing bindings remain available. No WorldSmith binary or runtime patch is included.
- Existing XGameSave asynchronous submission uses `SAVES.schedule` in `crates/larp-hle/src/modules/xgamesave.rs`; lifecycle shutdown drains outstanding saves. Preserved, not newly implemented or validated in Windows.
- Upstream updates are blocked in the native backend to prevent replacing this fork; the startup check is skipped. Existing update UI can report the development-channel restriction. Runtime component installation is unchanged.

New controls have English fallback text in the non-English catalogs. Restart the game after changing launch-only fields. Use an isolated test save and the fork's executable, not a stock executable selected in the paths page.

## Verification and outstanding work

The original 83 launcher tests plus 3 new preset tests passed in Node 22.16.0 with type stripping; 14 report/backup tests and 13 Python visual comparison tests also passed. Native configuration/command, camera and pressure regression cases were added to the existing Rust suites but could not be run here (no Rust/MSVC toolchain). The Tauri frontend production build, native Windows compilation and gameplay were not run. No performance or image-quality gain has been measured.

Still open: true device-loss recovery, frame generation reinitialization and frame pacing redesign, water/reflection shader correction, deeper city CPU optimization, Blackwell-specific optimization, verified WorldSmith compatibility, and benchmark-driven adaptive residency/quality tuning. Existing save queue is not changed. Do not confuse the new diagnostic controls with fixes for these items.

Use the supplied baseline guide for controlled A/B routes, frame captures and rollback. For a stock-like baseline, set Texture stability Off, Temporal history protection Auto, VRAM recovery protection Auto, RR guide age Auto, diagnostic switches Off, then restart. Compare the original executable separately. A preset changes several existing values; reset those individually to their previous values or restore a backed-up configuration if needed.
