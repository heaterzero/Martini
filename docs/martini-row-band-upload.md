# Guarded row-band upload review

- Off by default. `LARP_ROW_BAND_TOP_MIP=1` is for review only. Roll back by leaving it unset.
- Applies only to a whole, unshifted, CPU-readable, single-slice 2048x2048 RGBA-sized SW_64KB_S top mip with an exact 8,192-byte host row pitch. Other cases, hashes, a not-yet-ready pool, or an unavailable helper budget fall through.
- The bounded prewarm retains at most two 16 MiB CPU images. The next eligible upload can reuse a slot only after its last CPU reader releases it. The first request can fall back while prewarm runs.
- One writer and two decode helpers share the existing three-helper detile budget, plus the requesting thread. Finished bands go into an unpublished upload cut. Other levels still use the ordinary detiler. The handle and originating change are checked again before any upload or CPU image is queued or published. Existing GPU synchronization and queue ordering are unchanged.
- CPU staging forwards the single pooled Arc rather than flattening into a second image. It must not overwrite a slot held by a reader.
- Tests: shader, runtime, cache compatibility, launcher and packaging regressions are separate from the standalone adapter and held-lease tests. No offline result establishes gameplay FPS, building fidelity, coverage of this path in game, or results on other GPUs.
