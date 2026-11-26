// Shared replay constants (ARC-05). Source of truth: schemas/replay_v1.json (checked by tests).
import schema from '../../../schemas/replay_v1.json';

export const MAGIC = 'CQCR';
export const FORMAT_VERSION = 1;
export const SOLDIER_RECORD_BYTES = 12;

export const FLAG = {
  alive: 1 << 0,
  moving: 1 << 1,
  sprinting: 1 << 2,
  reloading: 1 << 3,
  fired: 1 << 4,
  hit: 1 << 5,
  sentCommand: 1 << 6,
} as const;

export const EV = {
  ShotFired: 1,
  BulletHitWall: 2,
  BulletHitSoldier: 3,
  BulletExpired: 4,
  Kill: 5,
  ReloadStart: 6,
  ReloadEnd: 7,
  DryFire: 8,
  Command: 9,
  MatchEnd: 10,
} as const;

export const PAYLOAD_BYTES: Record<number, number> = {
  1: 9, 2: 7, 3: 10, 4: 2, 5: 3, 6: 3, 7: 2, 8: 1, 9: 6, 10: 2,
};

export const END_REASONS = ['elimination', 'timeout_count', 'timeout_hp', 'draw'] as const;
export const DRAW_WINNER = 255;

export const sharedSchema = schema;
