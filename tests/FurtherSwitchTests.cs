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
            Console.WriteLine("FurtherSwitches tests passed."); return 0;
        }
    }
}
