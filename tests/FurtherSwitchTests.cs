using System;
using System.Collections.Generic;
namespace Foxhound {
    static class FurtherSwitchTests {
        static void Check(bool ok, string name) { if (!ok) throw new Exception(name); }
        public static int Main() {
            string normalized; List<string> errors;
            var entries = FurtherSwitches.Parse("VICTORY_WINDOWS_BAR_MB=0VICTORY_DSTORAGE_OLDEST_FIRST=0\rVICTORY_TEXTURE_NO_WAIT=0   VICTORY_WC_NO_BACK=0\r\nVICTORY_WC_NO_BACK=0\n# keep comment VICTORY_TEST=1\nADAPTER=NVIDIA GeForce RTX 5060 Ti\nVICTORY_HELPER_PRIORITY=-1", out normalized, out errors);
            Check(errors.Count == 0 && entries.Count == 6, "joined switches, line endings, same duplicates, comment");
            Check(entries["VICTORY_WINDOWS_BAR_MB"] == "0" && entries["VICTORY_DSTORAGE_OLDEST_FIRST"] == "0", "separate adjacent switches");
            Check(entries["VICTORY_ADAPTER"] == "NVIDIA GeForce RTX 5060 Ti", "spaces in value");
            string again; List<string> repeat;
            FurtherSwitches.Parse(normalized, out again, out repeat);
            Check(again == normalized && repeat.Count == 0, "idempotence");
            FurtherSwitches.Parse("WC_NO_BACK=0\nVICTORY_WC_NO_BACK=1", out normalized, out errors);
            Check(errors.Count == 1 && normalized.Contains("VICTORY_WC_NO_BACK=1"), "conflicting duplicate retained");
            FurtherSwitches.Parse(normalized, out again, out repeat);
            Check(repeat.Count == 1, "conflict survives normalization");
            FurtherSwitches.Parse("VICTORY_WAVE_WHY=1'\nVICTORY_REFRESH_FRONT_CHUNK_SIZE=33\nBROKEN", out normalized, out errors);
            Check(errors.Count == 3, "malformed values and line");
            entries = FurtherSwitches.Parse("VICTORY_AMBIENT_AIR_MAX=0.05\nVICTORY_THIN=0\nVICTORY_ASYNC_SUBMIT=0", out normalized, out errors);
            Check(errors.Count == 0 && entries.Count == 3, "fog cap and synchronous isolation");
            FurtherSwitches.Parse("VICTORY_AMBIENT_AIR_MAX=NaN\nVICTORY_THIN=2\nVICTORY_ASYNC_SUBMIT=invalid", out normalized, out errors);
            Check(errors.Count == 3, "invalid isolation values");
            entries = FurtherSwitches.Parse("VICTORY_REFLECT_MAX=0.25\nVICTORY_DESCRIPTOR_SAFE_HASH=1\nVICTORY_WAVE_DEEP_THREAD=1\nVICTORY_BVH_PREFLIGHT=1", out normalized, out errors);
            Check(errors.Count == 0 && entries.Count == 4, "compatibility switches");
            FurtherSwitches.Parse("VICTORY_REFLECT_MAX=Infinity\nVICTORY_DESCRIPTOR_SAFE_HASH=2\nVICTORY_WAVE_DEEP_THREAD=bad\nVICTORY_BVH_PREFLIGHT=-1", out normalized, out errors);
            Check(errors.Count == 4, "invalid compatibility switches");
            entries = FurtherSwitches.Parse("VICTORY_WAVE_ACTIVE_LOOP=1", out normalized, out errors);
            Check(errors.Count == 0 && entries.Count == 1, "checked active loop switch");
            FurtherSwitches.Parse("VICTORY_WAVE_ACTIVE_LOOP=2", out normalized, out errors);
            Check(errors.Count == 1, "invalid checked active loop switch");
            // 0.10.6.2: stall watchdog, core-aware worker plan and log queue switches, at their bounds.
            entries = FurtherSwitches.Parse("VICTORY_STALL_WATCH=0\nVICTORY_STALL_IP=0\nVICTORY_CORE_PLAN=1\nVICTORY_STALL_MS=20\nVICTORY_STALL_REPORT_MS=60000\nVICTORY_STALL_SAMPLE_MS=5\nVICTORY_STALL_REPORTS=120\nVICTORY_LOG_QUEUE=0", out normalized, out errors);
            Check(errors.Count == 0 && entries.Count == 8, "stall switches at their bounds");
            entries = FurtherSwitches.Parse("VICTORY_STALL_WATCH=1 VICTORY_STALL_MS=10000VICTORY_STALL_REPORT_MS=50\nSTALL_SAMPLE_MS=200\nSTALL_REPORTS=1\nLOG_QUEUE=1048576", out normalized, out errors);
            Check(errors.Count == 0 && entries.Count == 6 && entries["VICTORY_STALL_MS"] == "10000" && entries["VICTORY_LOG_QUEUE"] == "1048576", "stall switches joined and unprefixed, other bounds");
            FurtherSwitches.Parse("VICTORY_STALL_WATCH=2\nVICTORY_STALL_IP=off\nVICTORY_CORE_PLAN=-1\nVICTORY_STALL_MS=19\nVICTORY_STALL_REPORT_MS=60001\nVICTORY_STALL_SAMPLE_MS=4\nVICTORY_STALL_REPORTS=0\nVICTORY_LOG_QUEUE=1048577", out normalized, out errors);
            Check(errors.Count == 8, "stall switches out of range");
            FurtherSwitches.Parse("VICTORY_STALL_MS=10001\nVICTORY_STALL_REPORT_MS=49\nVICTORY_STALL_SAMPLE_MS=201\nVICTORY_STALL_REPORTS=121\nVICTORY_LOG_QUEUE=-1\nVICTORY_STALL_MS=100ms", out normalized, out errors);
            Check(errors.Count == 7, "stall switches over range, signed, with units and conflicting");
            foreach (string k in new string[] { "VICTORY_STALL_WATCH", "VICTORY_STALL_MS", "VICTORY_STALL_REPORT_MS", "VICTORY_STALL_SAMPLE_MS", "VICTORY_STALL_IP", "VICTORY_STALL_REPORTS", "VICTORY_CORE_PLAN", "VICTORY_LOG_QUEUE" })
                Check(Array.IndexOf(Settings.NotOfShaders, k) >= 0, "run-time switch left out of the shader stamp: " + k);
            // 0.10.6.2.1: the log writer's wait for warnings, 0..250 ms (default 10 in the code).
            entries = FurtherSwitches.Parse("VICTORY_LOG_WARN_WAIT_MS=0", out normalized, out errors);
            Check(errors.Count == 0 && entries["VICTORY_LOG_WARN_WAIT_MS"] == "0", "warning wait at its lower bound");
            entries = FurtherSwitches.Parse("LOG_WARN_WAIT_MS=250", out normalized, out errors);
            Check(errors.Count == 0 && entries["VICTORY_LOG_WARN_WAIT_MS"] == "250", "warning wait unprefixed at its upper bound");
            entries = FurtherSwitches.Parse("VICTORY_LOG_QUEUE=16384VICTORY_LOG_WARN_WAIT_MS=10", out normalized, out errors);
            Check(errors.Count == 0 && entries.Count == 2 && entries["VICTORY_LOG_WARN_WAIT_MS"] == "10", "warning wait joined to the log queue, its default");
            FurtherSwitches.Parse("VICTORY_LOG_WARN_WAIT_MS=251", out normalized, out errors);
            Check(errors.Count == 1, "warning wait over range");
            FurtherSwitches.Parse("VICTORY_LOG_WARN_WAIT_MS=-1", out normalized, out errors);
            Check(errors.Count == 1, "warning wait signed");
            FurtherSwitches.Parse("VICTORY_LOG_WARN_WAIT_MS=10ms", out normalized, out errors);
            Check(errors.Count == 1, "warning wait with a unit");
            FurtherSwitches.Parse("VICTORY_LOG_WARN_WAIT_MS=4294967296", out normalized, out errors);
            Check(errors.Count == 1, "warning wait past 32 bits");
            FurtherSwitches.Parse("VICTORY_LOG_WARN_WAIT_MS=", out normalized, out errors);
            Check(errors.Count == 1, "warning wait empty");
            Check(Array.IndexOf(Settings.NotOfShaders, "VICTORY_LOG_WARN_WAIT_MS") >= 0, "run-time switch left out of the shader stamp: VICTORY_LOG_WARN_WAIT_MS");
            // 0.10.6.2.1: Base writes the 0.9.x shortcuts out as off for every preset, keeps the 1 MiB floor for a
            // manual VICTORY_WC_NO_BACK=1, and leaves the helper priority as it was.
            Check(Array.IndexOf(Settings.Base, "VICTORY_WC_NO_BACK=0") >= 0 && Array.IndexOf(Settings.Base, "VICTORY_WC_NO_BACK=1") < 0, "Base: write-combined copy-back shortcut off");
            Check(Array.IndexOf(Settings.Base, "VICTORY_TEXTURE_NO_WAIT=0") >= 0 && Array.IndexOf(Settings.Base, "VICTORY_TEXTURE_NO_WAIT=1") < 0, "Base: texture no-wait shortcut off");
            Check(Array.IndexOf(Settings.Base, "VICTORY_WC_NO_BACK_MIN_KB=1024") >= 0, "Base: 1 MiB floor kept");
            Check(Array.IndexOf(Settings.Base, "VICTORY_HELPER_PRIORITY=1") >= 0, "Base: helper priority unchanged");
            // The assembled environment (no file is read or written): Base, then the presets, then the Further
            // switches, then Recovery's locks.
            Card noCard = new Card();
            foreach (string preset in new string[] { "foxhound", "combined", "recovery" })
            {
                bool recovery = preset == "recovery";
                Store s = new Store(); s.Set("runtime_preset", preset);
                Dictionary<string, string> env = Settings.Assemble(s, noCard);
                Check(env["VICTORY_WC_NO_BACK"] == "0" && env["VICTORY_TEXTURE_NO_WAIT"] == "0" && env["VICTORY_WC_NO_BACK_MIN_KB"] == "1024", "shortcuts off by default: " + preset);
                Check(env["VICTORY_HELPER_PRIORITY"] == (recovery ? "0" : "1"), "helper priority as before: " + preset);
                Check(Settings.SwitchOverrides(s, env).Count == 0, "no overrides without Further switches: " + preset);
                // Manual overrides win over Base (the 0.10.6.2 behaviour for an A/B), except under Recovery.
                s.Set("extra", "WC_NO_BACK=1\nVICTORY_TEXTURE_NO_WAIT=1");
                env = Settings.Assemble(s, noCard);
                string on = recovery ? "0" : "1";
                Check(env["VICTORY_WC_NO_BACK"] == on && env["VICTORY_TEXTURE_NO_WAIT"] == on, "Further switches of 1: " + preset);
                Check(env["VICTORY_WC_NO_BACK_MIN_KB"] == "1024", "1 MiB floor with a manual shortcut: " + preset);
                List<string> overrides = Settings.SwitchOverrides(s, env);
                Check(overrides.Count == (recovery ? 2 : 0), "overrides of manual shortcuts: " + preset);
                if (recovery) Check(overrides.Contains("VICTORY_TEXTURE_NO_WAIT: requested 1; effective 0") && overrides.Contains("VICTORY_WC_NO_BACK: requested 1; effective 0"), "Recovery names the shortcuts it keeps off");
                s.Set("extra", "VICTORY_WC_NO_BACK=1\nWC_NO_BACK_MIN_KB=4096\nTEXTURE_NO_WAIT=0\nLOG_WARN_WAIT_MS=250");
                env = Settings.Assemble(s, noCard);
                Check(env["VICTORY_WC_NO_BACK"] == on && env["VICTORY_WC_NO_BACK_MIN_KB"] == "4096" && env["VICTORY_TEXTURE_NO_WAIT"] == "0", "manual floor and an explicit 0: " + preset);
                Check(env["VICTORY_LOG_WARN_WAIT_MS"] == "250", "warning wait passed through: " + preset);
                Check(Settings.SwitchOverrides(s, env).Count == (recovery ? 1 : 0), "overrides of a manual floor: " + preset);
                s.Set("extra", "");
                Check(!Settings.Assemble(s, noCard).ContainsKey("VICTORY_LOG_WARN_WAIT_MS"), "warning wait left to the code by default: " + preset);
            }
            // 0.10.6.2.1: this test program carries Launcher.cs's assembly attributes, so it reports what the launcher
            // does: the release's name as the product version (the log's "# launcher" line), a 4-part file version.
            Check(System.Windows.Forms.Application.ProductVersion == "0.10.6.2.1", "product version: " + System.Windows.Forms.Application.ProductVersion);
            System.Diagnostics.FileVersionInfo info = System.Diagnostics.FileVersionInfo.GetVersionInfo(System.Reflection.Assembly.GetEntryAssembly().Location);
            Check(info.ProductVersion == "0.10.6.2.1", "Windows product version: " + info.ProductVersion);
            Check(info.FileVersion == "0.10.6.21" && info.FileMajorPart == 0 && info.FileMinorPart == 10 && info.FileBuildPart == 6 && info.FilePrivatePart == 21, "Windows file version: " + info.FileVersion);
            Console.WriteLine("FurtherSwitches tests passed."); return 0;
        }
    }
}
