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

## After every `git pull`: rebuild

`git pull` updates the source but not the program. Rebuild on the login node before submitting, or the job
may fail with a confusing config error (for example a setting the old build does not know):

```bash
cd sim && cargo build --release
```

`train.sbatch` refuses to start (with this reminder) if any source file is newer than the binary. It does
not rebuild by itself because compute nodes may have no internet access to fetch crates.

## Submitting jobs: the syntax

`train.sbatch` is configured with environment variables (`RUN`, `CONFIG`, `BUDGET`, `RESUME_ARGS`); `sbatch`
passes your environment on to the job. These are equivalent:

```bash
RUN=runs/mine CONFIG=sim/configs/mine.toml sbatch scripts/hellbender/train.sbatch
```

```bash
sbatch --export=ALL,RUN=runs/mine,CONFIG=sim/configs/mine.toml scripts/hellbender/train.sbatch
```

`sbatch` options on the command line override the `#SBATCH` lines in the script, for example:

```bash
sbatch --time=02:00:00 --cpus-per-task=16 --partition=NAME scripts/hellbender/train.sbatch
```

**Threads:** the job uses every CPU Slurm allocated on the node (`SLURM_CPUS_ON_NODE`), so
`--ntasks=1 --cpus-per-task=N` and `--ntasks=N --cpus-per-task=1` both give N threads. `THREADS=16` overrides it.
One process cannot span nodes, so keep `--nodes=1` and N at most the CPUs of one node
(`sinfo -p requeue -o "%P %c %m %D"`). Check the first line of the job output: "with N threads".
`sbatch --test-only ...` checks a request and shows the estimated start without submitting.

**Time budget:** if `BUDGET` is unset the job uses `[run] time_budget` from the run's config (default
4h45m); `BUDGET=3h` overrides it. A resumed run uses the config stored in its checkpoint, so edit the
budget there with `BUDGET=...` or `RESUME_ARGS="--config new.toml --allow-config-change"`. Keep the
budget about 15 minutes below the `--time` limit.

## Sensor setup used for training

`baseline.toml` and the curriculum configs use the hybrid sensors with bearing inputs for the two closest
enemies and friends (39 inputs). A genome only works with the sensor settings it was trained with, so a
run started before this change (for example `runs/curriculum` from an older checkout) cannot be resumed
with the new configs: start a new run folder instead.

## If training does not improve: the two-stage curriculum

On the full 100 x 100 arena the spec's default schedule can stall. Within a couple of generations
the population learns to stop shooting its own teammates, soldiers rarely meet an enemy, every
match is a 300 s timeout with no kills, and mean fitness sits at about 30 (the draw payoff). Check
with the `timeout_fraction` and `terms_mean.kills` columns of `generations.jsonl`.

The fix is to learn to fight on the small arena first, against the scripted bot, then continue on
the full arena. Stage 1 (30 x 30, `ga.baseline_matches = 4`):

```bash
RUN=runs/curriculum CONFIG=sim/configs/curriculum_stage1.toml sbatch scripts/hellbender/train.sbatch
```

Watch `win_rate_vs_baseline` in `runs/curriculum/generations.jsonl`. When it is clearly rising
(for example above 0.5, or after one full session), stop the job so it checkpoints, then start
stage 2 on the same run (it keeps the evolved brains and switches to 100 x 100):

```bash
scancel --signal=USR1 JOBID
```

```bash
RUN=runs/curriculum RESUME_ARGS="--config sim/configs/curriculum_stage2.toml --allow-config-change" sbatch scripts/hellbender/train.sbatch
```

After that first stage-2 job, the checkpoint stores the stage-2 config, so later jobs and requeues
need no extra arguments. Expect the first stage-2 generations to look worse (matches are long again).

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
