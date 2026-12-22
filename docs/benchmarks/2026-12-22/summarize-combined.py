# SPDX-License-Identifier: GPL-3.0-or-later
"""Recalculate the published numeric combined-batch observations."""
import csv
import math
import statistics
import sys
from collections import defaultdict

path = sys.argv[1] if len(sys.argv) > 1 else "combined-batches.csv"
groups = defaultdict(list)
pairs = defaultdict(list)
with open(path, newline="", encoding="utf-8-sig") as stream:
    for row in csv.DictReader(stream):
        if row["variant"] not in ("A", "B") or row["parity"] != "pass":
            raise ValueError("Unexpected variant or parity failure")
        value = float(row["batch_ms"])
        if not math.isfinite(value) or value < 0:
            raise ValueError("Invalid latency")
        groups[row["run"], row["variant"]].append(value)
        pairs[row["run"], int(row["pair"]), row["variant"]].append(value)

for (run, variant), observations in sorted(groups.items()):
    values = sorted(observations)
    p95, p99 = [values[math.ceil(len(values) * p) - 1] for p in (0.95, 0.99)]
    print(f"{run} {variant}: n={len(values)} median={statistics.median(values):.3f} "
          f"p95={p95:.3f} p99={p99:.3f} max={max(values):.3f} "
          f"under20={sum(x < 20 for x in values)}")
for run in sorted({key[0] for key in pairs}):
    savings, ratios = [], []
    for pair in sorted({key[1] for key in pairs if key[0] == run}):
        a, b = (statistics.median(pairs[run, pair, v]) for v in ("A", "B"))
        savings.append(a - b)
        if b > 0:
            ratios.append(a / b)
    print(f"{run}: paired process-median saving={statistics.median(savings):.3f} ms; "
          f"median paired ratio={statistics.median(ratios):.3f}x")
