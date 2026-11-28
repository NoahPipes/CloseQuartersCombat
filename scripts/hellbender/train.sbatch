#!/bin/bash
# Train CloseQuartersCombat on Hellbender in one 5-hour Slurm job (SPEC 16.2).
# Submit from the repository root:   sbatch scripts/hellbender/train.sbatch
# The first job starts a new run; later jobs resume it from the latest checkpoint.
#SBATCH --job-name=cqc-train
#SBATCH --time=12:00:00
#SBATCH --nodes=1
#SBATCH --ntasks=1
#SBATCH --cpus-per-task=400          # adjust to the partition
#SBATCH --mem=32G
#SBATCH --signal=B:USR1@600         # SIGUSR1 10 minutes before the time limit
#SBATCH --output=runs/%x-%j.out
##SBATCH --partition=<check the Hellbender documentation>

set -euo pipefail
RUN=${RUN:-runs/baseline_01}
CONFIG=${CONFIG:-sim/configs/baseline.toml}
# Time budget for this session. Leave BUDGET unset to use `[run] time_budget` from the config
# (default 4h45m); set it (e.g. BUDGET=3h) to override the config. Keep it about 15 minutes
# below the --time limit above so the final checkpoint and replays finish.
BUDGET=${BUDGET:-}
# Threads: THREADS if set, otherwise every CPU Slurm allocated on this node (so both
# `--ntasks=1 --cpus-per-task=N` and `--ntasks=N --cpus-per-task=1` use all N), otherwise the
# simulator's own default (SLURM_CPUS_PER_TASK, then all cores).
THREADS=${THREADS:-${SLURM_CPUS_ON_NODE:-}}
THREADS_ARGS=""
if [ -n "$THREADS" ]; then
  THREADS_ARGS="--threads $THREADS"
fi
BUDGET_ARGS=""
if [ -n "$BUDGET" ]; then
  BUDGET_ARGS="--time-budget $BUDGET"
fi
# Extra arguments for `resume`, e.g. to switch config:
#   RESUME_ARGS="--config sim/configs/curriculum_stage2.toml --allow-config-change"
RESUME_ARGS=${RESUME_ARGS:-}
BIN=./sim/target/release/cqc-sim
mkdir -p runs

if [ ! -x "$BIN" ]; then
  echo "building $BIN"
  (cd sim && cargo build --release)
fi
# A stale binary (sources updated by `git pull` but not rebuilt) fails in confusing ways, e.g. a
# config using a newer setting is rejected. Do not rebuild here (compute nodes may have no internet
# to fetch crates): tell the user to rebuild on the login node.
if [ -n "$(find sim -type f -not -path '*/target/*' \( -path '*/src/*' -o -name build.rs -o -name Cargo.toml -o -name Cargo.lock -o -name rust-toolchain.toml \) -newer "$BIN" -print -quit)" ]; then
  echo "error: $BIN is older than the source code. On the login node run:  cd sim && cargo build --release" >&2
  exit 1
fi

# A run directory without a checkpoint (e.g. preempted before the first one was written) cannot be
# resumed and `train` refuses to overwrite it: move it aside and start fresh.
if [ -d "$RUN" ] && [ ! -f "$RUN/checkpoints/latest.txt" ]; then
  mv "$RUN" "$RUN.unresumable-$(date +%Y%m%dT%H%M%S)"
  echo "moved checkpoint-less $RUN aside"
fi

# exec so the simulator itself receives SIGUSR1/SIGTERM from Slurm and checkpoints cleanly.
if [ -f "$RUN/checkpoints/latest.txt" ]; then
  # shellcheck disable=SC2086
  exec "$BIN" resume "$RUN" $THREADS_ARGS $BUDGET_ARGS $RESUME_ARGS
else
  # shellcheck disable=SC2086
  exec "$BIN" train --config "$CONFIG" --out "$RUN" $THREADS_ARGS $BUDGET_ARGS
fi
