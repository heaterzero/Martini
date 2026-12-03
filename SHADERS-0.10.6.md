# Shader compatibility preview 0.10.6

Based on 0.10.5. Existing default rendering behavior is retained. The opt-in `VICTORY_WAVE_ACTIVE_LOOP=1` retry attempts the original IR plus a bounded number of existing transformed IR forms. Only Wave64 compute with exactly 64 threads on a Wave32 host qualifies. It requires one identified enclosing branch and a straight-line loop with an EXEC-shrinking `s_andn2_wrexec_b64` / `s_cbranch_scc1` latch, no side entries, no re-entry from its exit, and no indirect exits. The existing structure and lowering passes must still succeed. Explicit `VICTORY_WAVE_WIDE=0` disables this retry. This does not force local half-wave results or add a new general Wave64 emulation algorithm.

The loop guard has four native Rust test functions in `active_loop.rs`, compiled and run by the Windows build script. Python tests check profile isolation, integration and log comparison. Native compilation and GPU execution were not available during packaging; the retry is experimental, not a proof of convergence or shader correctness. The 26 game shader binaries were not available for individual validation, and no reduction in their failure count is claimed. A GPU hang is still possible with an experimental translator. Keep the baseline executable and switch profile.

## Test sequence

1. Build with `powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1 -OpenOutput -ShaderTests`.
2. Install both matching binaries and run `Rendering-Baseline-Switches.txt` first.
3. Retest the same scene with `Wave-Checked-Loop-Switches.txt` (only the new option differs).
4. Optionally use `Wave-Combined-Retry-Switches.txt` to combine the new retry with the 0.10.5 deep threading retry. Do not enable unrestricted widening or approximate half-waves.
5. Compare the two full runtime logs using `python .\scripts\compare_shaders.py "baseline.log" "retest.log"`. A missing failure record is not a successful translation unless a corresponding success record is present. Successful translation is not proof of correct GPU output.

Full descriptor virtualization, phone display, geometry and ray tracing remain separate issues. All prior diagnostic profiles are included.
