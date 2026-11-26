// Mouse aiming for the human soldier: turn toward the cursor using the same turn-rate limit as
// every other soldier (the action is a turn fraction in [-1, 1]).

/** Turn fraction that rotates `heading` toward `target` within one tick at `maxTurn` rad/tick. */
export function turnToward(heading: number, target: number, maxTurnPerTick: number): number {
  let d = target - heading;
  while (d > Math.PI) d -= Math.PI * 2;
  while (d < -Math.PI) d += Math.PI * 2;
  return Math.max(-1, Math.min(1, d / Math.max(1e-6, maxTurnPerTick)));
}
