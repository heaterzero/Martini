# VODKA 0.7.1 · Texture stability

**Start with Streaming.** If the texture itself stops changing but fine lines still sparkle when you pan, try Balanced. Use Soft only if its loss of detail is acceptable. This is an experimental source branch. The Windows build and gameplay results still need verification.

## Set up a comparison on an 8 GB card

1. Extract the kit to a new directory. Run **Create-Source.cmd**, then **Build-Portable.cmd** with the prerequisites in **START-HERE.txt** installed. Leave the original installation alone. Use the actual test copy of the launcher and runtime. Check the data and cache paths before Play.
2. For a fresh profile, try Series S at 1920 × 1080, Full shader preparation, automatic memory budgets, background shader workers on Auto, and default mip bias. Leave frame generation and mods off for the first comparison. When reproducing a known problem, keep the existing resolution, upscaler, texture detail and other settings fixed across runs.
3. Choose **Settings → Graphics → Texture stability**. Relaunch the game after changing this option. The separate **Shader preparation** setting has its own Balanced choice. Keep it on Full for this comparison.
4. Test Off twice to see ordinary variation. Then test Streaming, followed by Balanced if necessary. Switch only one setting per run. For persistent low VRAM headroom with rises in texture pressure, compare **Texture detail → 1 level down** separately. Leave the defaults for shader heap and memory quotas alone during this test.
5. Once a mode passes, repeat it with 2× frame generation, then with WorldSmith. Check the same area, two menu transitions, a cutscene, the HUD, your saved controls and reloading the test save.

| Graphics mode | What the fork changes | What to look for |
|---|---|---|
| Off, the default | Leaves the new sampling, history and memory recovery policies disabled. The CPU counting change and diagnostics remain in the fork. | Use this for a within-build baseline. Use the original executable for a stock comparison. |
| Streaming | Checks streamed 2D coverage, allows a later full read to repair gaps and adds a margin before undoing moderate memory pressure. | Whole surfaces switching between sharp and blurry levels, especially on approach. |
| Balanced | Adds a −0.5 floor on the combined mip bias for eligible samplers and resets certain stale frame histories. | Distant roofs, fences or markings that sparkle in motion. Check text and road detail for softness. |
| Soft | Same protections as Balanced with a 0.0 floor. Positive bias stays positive. | Compare sparkle with retained detail. Return to Streaming or Balanced if the image loses too much texture. |

### Identify the symptom first

- **A whole surface swaps detail or flashes during a drive.** Watch the same road markings, storefront or wall while approaching and after stopping. Compare Streaming to Off. A lower-resolution surface that stays blurry is a regression even if it flickers less.
- **Fine edges crawl during movement.** Try a slow, repeatable pan in Balanced. Then compare Soft. These modes do not affect every shader or static sampler. Since they also change history handling, judge sharpening on continuous pans away from camera cuts.
- **Water sparkles at night or a moving object leaves a trail.** Test a fixed shoreline with the same time and weather. Compare motion on the water with a stationary sign and its reflected edge. Keep frame generation off. Test Ray Reconstruction separately if available. If only reflections change, examine their temporal resolve and the depth and velocity inputs. Changing texture streaming alone may have no effect.
- **Two surfaces alternate with a tiny camera movement.** Investigate depth precision, overlapping geometry or a level-of-detail transition. The fork does not change depth ordering.
- **A flash occurs only after a menu, teleport or cut.** Compare frame generation off and 2×. Record the first frame that shows a stale image or HUD. Test the output-size change independently.

## Collect evidence

**Visual-Test.cmd** starts the portable launcher with full-resolution PNG capture. Close other copies first. Use B in the command window, return to the scene within five seconds and hold the camera still. The script requests 12 consecutive frames using the runtime's existing trigger. Q ends the prompt. Close the launcher and game to stop capture. The runtime can save a few extra numbered frames at startup. Keep captures private and check for consecutive frame numbers. A burst can consume substantial disk space. Verify the issue during ordinary play too, since capture changes rendering timing. Use a display recording for artifacts seen only on interpolated frames.

**Capture.cmd** is for a separate timing run. Warm the shader cache, drive one 120-second route three times per mode, alternating run order. Open **Frame-Report.html** and load the launcher log from **Console → Open Logs Folder**. Choose matching sessions and trim menus and loading screens. Compare the median across runs for frame time p99, 1% low, hitches per minute and VRAM headroom. Compare identical hitch thresholds. These are title frame intervals. Displayed frame generation rates are separate.

The report counts two interventions. **Partial textures limited to ready levels** means a partial 2D chain was restricted to its complete lower-detail levels. **Earlier textures retained** means an unusable replacement was withheld. The counters count events, including repeated attempts on one texture. A dash indicates missing data. Zero indicates a covered interval without that event. Neither count measures visible flicker. Leave the existing `LARP_FILLED_LEVELS` default enabled for view clamping.

For a stricter comparison use the included `docs/visual-regression.md` procedure and `scripts/visual_compare.py --sequence` in the restored source. Compare reference, repeat and candidate in matched scenes. Reject runs with unmatched motion, missing draws, crashes or lost detail. A useful release gate is no visible unintended texture swaps in three repeated passes of a previously failing scene, with frame pacing within normal repeat variation. This target still needs gameplay verification.

## Engineering status for all ten priorities

Paths below are relative to the restored Source directory. GPU paths are under `crates/larp-gpu/src/`.

| Priority | In this branch | Next test or implementation |
|---|---|---|
| 1 · 8 GB VRAM | `cardmem.rs` holds quality recovery at pressure levels 1 and 2 when within the smaller of 1/128 of the reported budget and 64 MiB of the target. A real refusal still raises pressure. Emergency levels can still fall. | Compare the number of pressure reversals and how long textures take to sharpen. Remove the hold if it traps a lower quality level. The margin is an experiment. |
| 2 · CPU in cities | `stability.rs` counts completed mip and slice pairs in an ordered range, with a direct check for a single pair. | Log pipeline, preparation and copy waits during a city route. Time the largest recurrent wait in CPU replay before changing scheduling. No measured game FPS gain yet. |
| 3 · Shader compilation | New **Advanced → Background shader workers** exposes the existing `pipeline/make.rs` cap via `LARP_IN_WORLD_PIPELINE_WORKERS`. Auto preserves an inherited override or the runtime default. Explicit choices are 1, 2 and 3. Urgent requests retain their own policy. | Compare Auto and one neighboring value. Separate first launch from warmed runs. Keep the pipeline manifest and driver identity checks. If draws disappear or pipeline waits rise, revert. |
| 4 · Frame generation | `dlssfg.rs` flags a likely cut in the DLSS and FSR paths. The experimental thresholds are a translation greater than 64 world units or a direction change greater than 90°. The FSR path also resets on feature replacement. `dlss.rs` tracks valid output-size changes per upscaling context. | Test fast pans, cuts, alt-tab, resize, menu and HUD transitions. Look for false resets on fast movement. The camera heuristic is specific to frame generation. Device-loss recovery and a new frame pacer remain future work. |
| 5 · Texture streaming | `mips.rs` accepts a full unshifted read after a partial in-place 2D update, widening only after every required piece lands. `texevents.rs` exposes the contiguous complete tail to views. When the new chain has no usable tail, the old verified tail can stay visible. | The first incomplete upload with no usable prior image retains the upstream fallback. Capture that path separately. Volumes, shifted reads and incomplete slices never qualify for widened recovery. |
| 6 · Graphics settings | Existing `crates/larp-game/src/settings.rs` separates `texture_detail` and `draw_scale`. Sun and local shadows are untested reset settings. Reflection quality is untested and startup-only following a reported live-change crash. | Change those experimental options one at a time while closed. Verify each with matching images and GPU timings before promoting it. Avoid `texture_quality`, whose reader the source has not identified. |
| 7 · Rendering quality | `mip_bias.rs` limits excessive negative bias on eligible dynamic samplers. Point, comparison, min/max reduction, flat-LOD and static samplers are excluded. | For water, compare scene and final frames, inspect motion vectors, disocclusion and reflection history. Review `crates/larp-shader/src/emit/by_hash/lds_bytes.rs` with the corresponding resolve rules. No water shader was replaced. |
| 8 · Launcher | Two persisted controls with validation, old-config defaults and translations in 12 locales. Existing hardware recommendations remain available. | Use matched results to design an optional 8 GB preset. Automatic performance tuning and a new named profile manager are pending. |
| 9 · Mods and controls | The backup tool inventories local DLL and ASI names and hashes, detects multiple WorldSmith filenames and saves local bindings. Existing mod loading and input rules remain intact. | Confirm one enabled copy across both Mods folders and check actual load logs, menu operation and bindings. A listed DLL alone cannot establish that a mod works. No WorldSmith code patch is included. |
| 10 · Stability | Verified portable snapshots, new regression tests and two report counters. Existing **GPU crash details** can collect device-removal information. | Use diagnostics for a crash reproduction, then disable them for timing. Test restoring to a fresh profile and reloading it. No automatic save migration or recovery is performed. |

### Backup and rollback

Close VODKA and the launcher, then run **Backup-Profile.cmd**. It copies the portable test data, local launcher configuration and root INI files named bindings, controls or options. It compares SHA-256 digests, records mod inventory and writes **verified.json** last in a new Backup folder. A missing verification file means the snapshot is incomplete. It refuses a custom save root. External bindings, additional mod folders, the original installation and game files are outside its scope.

To restore, close VODKA, keep the existing profile safe and copy the verified data and desired INI files into a fresh test folder. Check all saved paths before restoring a launcher configuration. To turn off the fork policies, set Texture stability to Off and Background shader workers to Auto, then restart. Keep the stock installation for a full rollback. Skip the upstream updater in this test copy.

### Research and limits

- VODKA reports [#1869 on late streaming](https://github.com/skuza-oss/vodka/issues/1869) and [#1375 on reflective edges](https://git.gtahub.st/github/skuza-oss--vodka/issues/1375) describe distinct symptoms on 0.7.0. They do not establish the cause on this machine. [Proposal #1296](https://git.gtahub.st/github/skuza-oss--vodka/pulls/1296) gives a separate throughput hypothesis to test.
- Microsoft documents [changing residency budgets](https://learn.microsoft.com/en-us/windows/win32/direct3d12/residency), [sampler LOD offsets](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ns-d3d12-d3d12_sampler_desc), [pipeline caching](https://learn.microsoft.com/en-us/samples/microsoft/directx-graphics-samples/d3d12-pipeline-state-cache-sample-win32/) and [DRED diagnostics](https://learn.microsoft.com/en-us/windows/win32/direct3d12/use-dred).
- NVIDIA describes [scene changes and reset flags](https://github.com/NVIDIA-RTX/Streamline/blob/main/docs/ProgrammingGuideDLSS_G.md). AMD explains [temporal inputs and reactive masking](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/super-resolution-upscaler/). The fork's thresholds and bias floors are local engineering choices.
