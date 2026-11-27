#!/usr/bin/env python3
"""Summarize experiment runs into Markdown tables.

Reads OUT/s<seed>/<variant>/generations.jsonl and prints, per variant, the mean over seeds of the
main metrics, plus the per-seed best-vs-baseline win rate in generations 200-299.
"""
import json, os, statistics, sys

out = sys.argv[1] if len(sys.argv) > 1 else "runs/experiments"
runs = {}  # variant -> {seed: rows}
for sd in sorted(os.listdir(out)):
    if not sd.startswith("s"):
        continue
    for name in sorted(os.listdir(os.path.join(out, sd))):
        p = os.path.join(out, sd, name, "generations.jsonl")
        if os.path.exists(p):
            rows = [json.loads(l) for l in open(p) if l.strip()]
            if rows:
                runs.setdefault(name, {})[sd[1:]] = rows


def window(rows, key, a, b):
    v = [d[key] for d in rows if d.get(key) is not None and a <= d["generation"] < b]
    return statistics.mean(v) if v else float("nan")


def first_cross(rows):
    for i in range(len(rows)):
        w = [d.get("population_win_rate_vs_baseline") or 0 for d in rows[max(0, i - 49): i + 1]]
        if statistics.mean(w) > 0.1:
            return rows[i]["generation"]
    return None


def mean(xs):
    xs = [x for x in xs if x == x]
    return statistics.mean(xs) if xs else float("nan")


print("| Variant | Seeds | Best vs baseline 0–99 | 100–199 | 200–299 | per seed (200–299) | Population vs baseline 200–299 | Accuracy 200–299 | Friendly dmg 200–299 | Timeouts 200–299 | First gen, rolling pop. win rate > 0.1 | s/gen |")
print("|---|---|---|---|---|---|---|---|---|---|---|---|")
for name in sorted(runs, key=lambda n: -mean([window(r, "win_rate_vs_baseline", 200, 300) for r in runs[n].values()])):
    rs = runs[name]
    per = " / ".join(f"{window(r, 'win_rate_vs_baseline', 200, 300):.2f}" for _, r in sorted(rs.items()))
    firsts = [first_cross(r) for r in rs.values()]
    fs = " / ".join(str(f) if f is not None else "–" for f in firsts)
    print(
        f"| {name} | {len(rs)} "
        f"| {mean([window(r, 'win_rate_vs_baseline', 0, 100) for r in rs.values()]):.3f} "
        f"| {mean([window(r, 'win_rate_vs_baseline', 100, 200) for r in rs.values()]):.3f} "
        f"| {mean([window(r, 'win_rate_vs_baseline', 200, 300) for r in rs.values()]):.3f} "
        f"| {per} "
        f"| {mean([window(r, 'population_win_rate_vs_baseline', 200, 300) for r in rs.values()]):.3f} "
        f"| {mean([window(r, 'accuracy_mean', 200, 300) for r in rs.values()]):.3f} "
        f"| {mean([window(r, 'friendly_fire_mean', 200, 300) for r in rs.values()]):.1f} "
        f"| {mean([window(r, 'timeout_fraction', 200, 300) for r in rs.values()]):.2f} "
        f"| {fs} "
        f"| {mean([statistics.mean(d['wall_time_s'] for d in r) for r in rs.values()]):.2f} |"
    )
