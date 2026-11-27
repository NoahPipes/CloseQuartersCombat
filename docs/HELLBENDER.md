# Running CloseQuartersCombat on Hellbender

Hellbender (University of Missouri) gives you sessions of at most 5 hours, through Open OnDemand
desktops or Slurm batch jobs. Training is built for that: it stops cleanly before its time budget,
writes a checkpoint, and `resume` continues from exactly where it stopped (same results as an
uninterrupted run).

## One-time setup

From an OnDemand shell (or `ssh` login), in your home directory:

```bash
curl https://sh.rustup.rs -sSf | sh -s -- -y --profile minimal
```

The `--profile minimal` matters: the default profile also downloads the offline Rust documentation
(about 20,000 small files), which is very slow on cluster filesystems and is never used here.
Do the install and the build on a login node, not inside a compute job.

```bash
source "$HOME/.cargo/env"
```

```bash
git clone https://github.com/NoahPipes/CloseQuartersCombat.git
```

```bash
cd CloseQuartersCombat/sim && cargo build --release
```

If you already installed Rust with the default profile, run `rustup set profile minimal` and
`rustup component remove rust-docs`. The first `cargo` command in `sim/` downloads the pinned
compiler (1.97.0, from `sim/rust-toolchain.toml`) once; that is a few minutes at most.

No root access or system packages are needed beyond the standard toolchain (HPC-05). The build
targets the `x86-64-v3` CPU level (`sim/.cargo/config.toml`) so every node runs identical code; if a
node reports "illegal instruction", change it to `x86-64-v2` there and rebuild.

Check the config and the speed of a node:

```bash
./target/release/cqc-sim validate-config configs/baseline.toml
```

```bash
./target/release/cqc-sim bench --threads 32 --matches 4
```

## Option A: batch jobs (recommended)

Batch jobs keep running without a browser. From the repository root:

```bash
sbatch scripts/hellbender/train.sbatch
```

The script starts `runs/baseline_01` the first time and resumes it afterwards. Set `RUN`, `CONFIG`
or `BUDGET` to change the run directory, config or time budget, and edit `--cpus-per-task` and
`--partition` for your allocation. Slurm sends `SIGUSR1` ten minutes before the limit; the simulator
finishes the current generation, checkpoints and exits 0.

Create the output folder before submitting, because Slurm opens the `--output` file before the
script runs and a missing `runs/` folder makes the job fail without a log:

```bash
mkdir -p runs
```

If Slurm warns that the job went to the `requeue` partition, it can be preempted by higher-priority
jobs. That is safe: the simulator checkpoints on SIGTERM and the requeued job resumes from the
checkpoint. If you would rather not be preempted, set `--partition` in `train.sbatch` to one you
are allowed to use.

To queue several 5-hour sessions back to back:

```bash
scripts/hellbender/chain.sh 6
```

Watch progress:

```bash
tail -f runs/cqc-train-*.out
```

## Option B: an OnDemand desktop session

```bash
cd CloseQuartersCombat
```

```bash
./sim/target/release/cqc-sim train --config sim/configs/baseline.toml --out runs/baseline_01 --time-budget 4h45m
```

Next session:

```bash
./sim/target/release/cqc-sim resume runs/baseline_01 --time-budget 4h45m
```

## What happens during a session

* One progress line per generation: generation, best and mean fitness, win rate vs the scripted
  baseline (every `ga.benchmark_every` generations), seconds per generation and how many more
  generations fit in the budget. The same lines go to `runs/<name>/logs/session_<utc>.log`.
* A checkpoint every `run.checkpoint_every_minutes` (10) and at shutdown; at most 10 minutes of work
  is lost on a hard kill. The newest `run.keep_checkpoints` (3) are kept.
* Thread count defaults to `SLURM_CPUS_PER_TASK` when set, otherwise all cores.
* `Ctrl-C`, `SIGTERM` or `SIGUSR1`: finish the generation, checkpoint, exit 0. A second `Ctrl-C` exits
  immediately.
* `resume` refuses to continue if the config changed, unless you pass `--config new.toml
  --allow-config-change` (every changed key is logged).

## Getting results off the cluster

Copy `runs/<name>/replays/` and `runs/<name>/generations.jsonl` to your laptop with the OnDemand
file browser, `scp` or `rsync`:

```bash
rsync -av hellbender:CloseQuartersCombat/runs/baseline_01/ ./runs/baseline_01/
```

Then open the visualizer (local `npm run dev` in `viz/`, or the GitHub Pages site), click **Open run
folder…** and pick the run folder: the replay list and the training dashboard load from it. No server
is needed.

## Useful commands

```bash
./sim/target/release/cqc-sim export-champion runs/baseline_01 --generation latest --out best.json
```

```bash
./sim/target/release/cqc-sim match --a best.json --b baseline --seed 7 --replay best_vs_baseline.cqr
```

```bash
./sim/target/release/cqc-sim tournament --genomes champions/ --matches 20 --baseline
```
