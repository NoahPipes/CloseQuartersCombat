// Replay data model (SPEC 15.3). Field names mirror the Rust reader's JSON for easy comparison.

export interface TeamInfo {
  team: number;
  name: string;
  controller: string;
  genome_id: string | null;
  generation: number | null;
  fitness: number | null;
}

export interface TeamStats {
  kills: number;
  deaths: number;
  damage_dealt: number;
  damage_taken: number;
  friendly_damage: number;
  friendly_kills: number;
  shots: number;
  hits: number;
  accuracy: number;
  survivors: number;
  remaining_hp: number;
  commands: number[];
  [k: string]: unknown;
}

export interface ReplayHeader {
  format: string;
  format_version: number;
  sim_version: string;
  created_utc: string;
  run: string;
  match_seed: number;
  map_seed: number;
  tick_rate: number;
  brain_interval: number;
  max_ticks: number;
  position_unit_m?: number;
  map: { grid_size: number; tile_size_m: number; rows: string[]; spawn_depth?: number };
  soldier_radius: number;
  soldier?: { walk_speed: number; sprint_speed: number; turn_rate_dps: number; sprint_turn_rate_dps: number };
  soldiers_per_team: number;
  max_hp?: number;
  weapon: {
    mag_capacity: number;
    reserve_rounds: number;
    muzzle_velocity_mps: number;
    max_range_m?: number;
    reload_time_s: number;
    reload_empty_time_s: number;
    muzzle_offset_m?: [number, number];
  };
  sensors?: { mode: string; rays_per_set: number; fov_deg: number; max_range_m: number; ray_angles_deg: number[] };
  comms: { hearing_radius_m: number; decay_s?: number };
  teams: TeamInfo[];
  result: { winner: number | null; reason: string; end_tick: number; duration_s?: number };
  stats: Record<string, TeamStats>;
  soldier_stats?: Array<Record<string, unknown>>;
  debug_channel: { enabled: boolean; inputs: number; outputs: number; input_names: string[]; output_names: string[] };
  generation?: number;
  kind?: string;
  [k: string]: unknown;
}

export type ReplayEvent =
  | { type: 'ShotFired'; shooter: number; bullet: number; x: number; y: number; angle: number }
  | { type: 'BulletHitWall'; bullet: number; x: number; y: number; face: number }
  | { type: 'BulletHitSoldier'; bullet: number; target: number; x: number; y: number; damage: number; quality: number; critical: boolean }
  | { type: 'BulletExpired'; bullet: number }
  | { type: 'Kill'; killer: number; victim: number; friendly: boolean }
  | { type: 'ReloadStart'; soldier: number; duration_ms: number }
  | { type: 'ReloadEnd'; soldier: number; mag: number }
  | { type: 'DryFire'; soldier: number }
  | { type: 'Command'; soldier: number; command: number; /** Ids of the teammates who heard it. */ heard_by: number[] }
  | { type: 'MatchEnd'; winner: number; reason: number }
  | { type: 'Unknown'; code: number; len: number };

export interface DebugRecord {
  soldier: number;
  inputs: Uint8Array;
  outputs: Int8Array;
}

/** Parsed replay with soldier state in flat typed arrays indexed by frame * soldierCount + id. */
export interface Replay {
  formatVersion: number;
  header: ReplayHeader;
  frameCount: number;
  soldierCount: number;
  unit: number;
  ticks: Uint32Array;
  x: Float32Array;
  y: Float32Array;
  heading: Float32Array;
  hp: Uint8Array;
  mag: Uint8Array;
  reserve: Uint8Array;
  flags: Uint8Array;
  reloadProgress: Uint8Array;
  /** Events per frame (shared empty array for frames without events). */
  events: ReplayEvent[][];
  /** Debug records per frame (empty when absent). */
  debug: DebugRecord[][];
  /** Size of the file as loaded (compressed if it was gzip). */
  sizeBytes: number;
}

/** A bullet reconstructed from ShotFired plus its terminating event. */
export interface Tracer {
  bullet: number;
  shooter: number;
  team: number;
  /** Frame index of the ShotFired event. */
  frame: number;
  ox: number;
  oy: number;
  angle: number;
  /** Distance travelled when it ended (Infinity if it never ended in the replay). */
  length: number;
  endFrame: number;
  endKind: 'wall' | 'soldier' | 'expired' | 'none';
  ex: number;
  ey: number;
}
