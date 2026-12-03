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
            Console.WriteLine("FurtherSwitches tests passed."); return 0;
        }
    }
}
