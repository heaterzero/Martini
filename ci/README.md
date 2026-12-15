# Verified stock replacement pack

The 182 files in `verified-stock-shaders/` are the exact stock **replacement** shaders and metadata from the owner's previously supplied `Wine-Dev19-Shader-Repair-v2.zip`. Every file matches the upstream published-pack SHA-256 manifest already in `crates/larp-gpu/tests/v072_cache_compat.rs`; all metadata matches the corresponding tracked shader source bytes. These are not a new shader translation or a performance optimization. The upstream replacement source and its provenance description are in `shaders/replace/README.md`, and original license and notices remain in the repository.

The aggregate pinned fingerprint is `0fa6e8f72eff21e413135767c7817a0e5c7a4218c5299b8c17e45dd4eca0fbd5`. The Windows package uses this pack only on explicit request, after validating the complete fingerprint, pinned shader source tree and retired policy, and clean checkout. The ordinary compiler-output packaging path remains available. No tests are removed or hash values changed. Changes to shaders require independent source and replacement-pack validation, not bypassing the check.

Keep development private. No game files, saves, caches, proprietary SDK downloads or personal diagnostics belong in this pack or the repository. Redistribution of the historical source and replacements has not been independently legally reviewed.
