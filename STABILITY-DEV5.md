# VODKA 0.7.1 Stability Dev 5

Experimental incremental fork of Dev 4 (20636dbc78dbf4204c21d9d8e687c826bdc7c1f9). Original launcher layout, game paths, mods, saves, updater protection and portable profile retained. No game files distributed. No executable is shipped; build locally on Windows.

## Runtime changes and limits

- **Texture submission identity:** `host.rs` forwards the exact `(handle, Arc<Hosted>)` pair associated with the submitted mip upload to `mips.rs`, including batched preludes. `sent_in` rejects stale handle generations and uncreated GPU resources, rather than reading a newer pending replacement from `Record::shown`. Existing command submission order and retirement synchronization remain in place. This is not a new fence-completion publication architecture; the GPU readback path still depends on existing queue order. It does not prove flicker is eliminated.
- **Unused texture cache:** `guarded_kept_limit` now steps from normal to 75%, 50%, 25%, and zero at pressure level 4. It uses existing pressure recovery rules and honors explicit cache limits. It changes unused retained entries only, not live texture eviction. Emergency eviction may increase reuploads; test pressure, p99 and visual quality together.
- **CPU relay:** ordered flight scan stops at first unfinished flight without constructing a temporary vector of fence records. Existing retirement order is preserved. This is a narrow CPU hot-path improvement, not a measured city FPS increase.
- **Device loss:** selected relay, queue ordering, copy, tile, residency and diagnostic fence checks reject UINT64_MAX as a removal sentinel. Residency waits validate the completed value after waking. Present reports removed/hung/reset/driver-internal errors via the existing fatal GPU diagnostic path. Only S_OK counts as a successful presentation. The launcher adds a link to the existing crash isolation configuration. A lost device still requires restarting the process; no automatic recreation of the global device or its resources, and not all fence paths are audited.
- **Ray Reconstruction:** validates single-sample, non-array 2D guide resources before preparing direct views, and rejects non-finite camera translation arithmetic. Existing SR fallback applies if guide preparation fails. This could increase fallback frequency; compare logs and images. No water shader or lighting algorithm replacement.
- **Frame generation:** clears warped output on DLSS disable/aside/resize, forgets stale inputs on resize, resets FSR cadence on mode switches/aside/resize, restores the post-rearm grace period on stuck DLSS retry, and counts successful FSR presents only. Existing Dev 4 overdue generated-frame policy retained. NVIDIA Streamline still owns DLSS pacing. No guarantee of complete recovery or a new universal pacer.

## Measurement-driven tuning

Dev 5 can select an A/B stability profile using verified repeated-run measurements, and import it into the original Graphics page. This is guided, offline tuning, not autonomous live tuning. No benchmark runs or GPU performance data are bundled.

1. Extract to a fresh folder and run Start-VODKA.cmd. Keep the known working Dev 2 installation and save backups separate. Start with Streaming, no mods, FG off, unchanged resolution and upscaler. Use the same route/time/weather and warmed cache for every test.
2. Save the baseline in slot A. Change exactly one stability policy, e.g. background shader workers Auto to 2, and save as B. Keep all other game settings and the diagnostic toggles identical. Capture three or more separate sessions for each using Capture.cmd. Use matched 120-second gameplay segments without loading/menu time. Confirm no lost detail, flicker regression or missing draws. Record settings as actually used, not desired settings.
3. Run Benchmark.cmd once to create benchmark.json. Edit paths, 1-based session numbers, start offset, duration, scene, and both profiles to match the actual sessions. Use `visualQualityVerified` and `profileMeasurementsVerified` only if you have manually checked both. The example is intentionally unverified. A same-build comparison with exactly one changed policy is required for a tuning profile. The repeat ranges must support the recommendation, with complete native FPS, 1% low, p99 and matching hitch metrics. A hold verdict emits no tuning profile.
4. Run Benchmark.cmd again. A successful comparison writes benchmark-result.json. Inspect the metrics and recommendation. Graphics > Benchmark-selected stability profile > Import into B replaces only slot B, never the running game settings. Load B explicitly to apply and restart when required. Confirm in another scene. A JSON import is schema-checked, not a cryptographic proof that the measurements occurred; only import your own results. Diagnostic flags follow the saved profile; switch them off for normal play after comparing.
5. If a GPU error occurs, keep the logs and use Configure crash isolation in the failure notice (opens Graphics). Apply the existing crash isolation action if appropriate, turn FG off separately, and relaunch manually. Do not overwrite or delete saves. Disable diagnostic overhead again before ordinary performance measurement.

## Research references

- Microsoft D3D12 residency: https://learn.microsoft.com/en-us/windows/win32/direct3d12/residency
- Fence removal sentinel: https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12fence-getcompletedvalue
- DRED: https://learn.microsoft.com/en-us/windows/win32/direct3d12/use-dred
- PIX timing captures: https://devblogs.microsoft.com/pix/timing-captures/
- NVIDIA Streamline integration: https://github.com/NVIDIA-RTX/Streamline/blob/main/docs/ProgrammingGuideDLSS_G.md and https://github.com/NVIDIA-RTX/Streamline/blob/main/docs/ProgrammingGuideDLSS_RR.md

The reference documentation informs API constraints, not the performance or correctness of this specific build.

## Validation and remaining work

111 JavaScript tests and 23 Python tests passed locally; strict targeted TypeScript check of stabilityProfiles.ts and syntax check of Benchmark.mjs passed. Four newly added Rust tests and changed existing cache-limit test are not executed here. Native Windows compilation, GPU execution, actual frame pacing and gameplay/visual improvements are unverified. The 12 non-English catalogs use English fallback strings for new controls. Do not skip build validation. Pending: complete device recreation, full fence-completion publication audit, measured city optimization, live texture eviction improvements, autonomous hardware tuning, full frame-generation lifecycle validation and water/reflection shader fixes. See prior Dev 2–4 notes for inherited functionality and limitations.
