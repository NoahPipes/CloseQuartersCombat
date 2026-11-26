#!/usr/bin/env python3
"""Summarize experiment runs (generations.jsonl) into a Markdown table for docs/EXPERIMENTS.md."""
import json, os, statistics, sys

out = sys.argv[1] if len(sys.argv) > 1 else "runs/experiments"
rows = []
for name in sorted(os.listdir(out)):
    p = os.path.join(out, name, "generations.jsonl")
    if not os.path.exists(p):
        continue
    L = [json.loads(l) for l in open(p) if l.strip()]
    if not L:
        continue
    def win(a, b):
        v = [d["win_rate_vs_baseline"] for d in L if d["win_rate_vs_baseline"] is not None and a <= d["generation"] < b]
        return statistics.mean(v) if v else float("nan")
    def pop(a, b):
        v = [d.get("population_win_rate_vs_baseline") for d in L if a <= d["generation"] < b and d.get("population_win_rate_vs_baseline") is not None]
        return statistics.mean(v) if v else float("nan")
    def avg(k, a, b):
        v = [d[k] for d in L if a <= d["generation"] < b]
        return statistics.mean(v) if v else float("nan")
    # First generation where the 50-generation rolling population win rate exceeds 0.1.
    first = None
    for i in range(len(L)):
        w = [d.get("population_win_rate_vs_baseline") or 0 for d in L[max(0, i - 49): i + 1]]
        if statistics.mean(w) > 0.1:
            first = L[i]["generation"]
            break
    n = len(L)
    rows.append((name, n, win(0, 100), win(100, 200), win(200, 300), pop(200, 300), avg("accuracy_mean", 200, 300),
                 avg("friendly_fire_mean", 200, 300), avg("timeout_fraction", 200, 300),
                 sum(avg(f"commands_per_match", 200, 300) if False else 0 for _ in []) , first,
                 avg("wall_time_s", 0, n)))
print("| Variant | Generations | Best vs baseline, gens 0–99 | 100–199 | 200–299 | Population vs baseline, 200–299 | Accuracy 200–299 | Friendly damage 200–299 | Timeout fraction 200–299 | First gen with rolling population win rate > 0.1 | s/generation |")
print("|---|---|---|---|---|---|---|---|---|---|---|")
for r in rows:
    name, n, w0, w1, w2, p2, acc, ff, to, _, first, wt = r
    print(f"| {name} | {n} | {w0:.3f} | {w1:.3f} | {w2:.3f} | {p2:.3f} | {acc:.3f} | {ff:.1f} | {to:.2f} | {first if first is not None else '–'} | {wt:.2f} |")
