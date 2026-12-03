# Foxhound Unified 0.9.0 — source preview, NOT a complete upstream merge

Base: user's Foxhound-Mandy Combined 0.8.2.4, with all existing source retained.

New code:
- Opt-in global oldest-submitted request scheduling across DirectStorage lanes, inspired by ReVIctory. Original weighted scheduling is the default; per-lane FIFO, staging limits and status completion rules are retained. This is not ReVIctory's actual software page table or complete streaming implementation.
- Existing Windows GPU upload window code hardened: checked atomic reservation, bounded by live VRAM and driver capability; unknown budget uses original copy path. No AMD driver patch is included. This is not zero-copy for all title memory.
- Launcher adds isolated streaming, GPU upload (256 MiB, detected NVIDIA with at least 12 GB), and combined experimental presets. Existing Combined remains default. Existing Further switches override preset values; remove manual overrides for clean comparisons. WC_BAR disabled in presets, not a fix for its GPU coherency problem.
- Existing DLSS/FG, lighting, shader, and memory pressure paths are retained.

Not implemented: software page table and its invalidation/synchronization protocol; ReVIctory's texture and residency changes, overlay, live settings, FSR changes, hang dumps; Linux RADV/vkd3d/Wine patches. These require upstream full source and Windows GPU testing. No new executable supplied.

Upstreams: https://github.com/ReTerryDavis/ReVIctory ; https://github.com/lobomfz/VIctory-xmem . No upstream code copied in this preview. Original license and notices retained.

Build on Windows (normal user, Rustup and Visual Studio C++ build tools/Windows SDK installed): `powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-Unified.ps1`. The pinned Rust toolchain is specified by the original project. Outputs are in `target/unified-0.9.0-preview`. Only after successful build, copy the new pair of executables to a separate copy of the working Foxhound installation, retaining its external DLLs, then launch normally. The launcher still shares the original saved settings and data paths, so back up settings and saves first; do not run both at once. No game files included.

Test: first existing Combined, then streaming only, then GPU upload only, then both. Match scene, save, settings, driver and shader warm-up. Measure real FPS with frame generation disabled, median/p95 frame time, texture correctness, RAM and VRAM. Revert to Combined if anything regresses. The experimental scheduling changes priority behavior; potential stalls and GPU-memory visibility issues require testing. BAR is opportunistic and may allocate nothing. No promised gains.

Verification: source edits and archive integrity checked; Rust/C# compilation, added Rust unit tests and Windows gameplay have NOT run in this environment. Upstream source archives could not be fetched.
