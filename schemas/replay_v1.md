# Replay format v1: shared constants

The machine-readable source of truth is [`replay_v1.json`](replay_v1.json). It is checked by
`sim/crates/cqc-core/src/replay/format.rs` (`constants_match_shared_schema`) and
`viz/tests/unit/parser.test.ts` (`shared schema constants`), so a change on one side without the
other fails CI (ARC-05). The full layout is described in [`docs/REPLAY_FORMAT.md`](../docs/REPLAY_FORMAT.md).

| Flag bit | Meaning |
|---|---|
| 0 | alive |
| 1 | moving (speed > `weapon.moving_speed_threshold_mps`) |
| 2 | sprinting |
| 3 | reloading |
| 4 | fired this tick |
| 5 | hit this tick |
| 6 | sent a command this tick |
| 7 | reserved (0) |

| Code | Event | Payload (bytes) |
|---|---|---|
| 1 | ShotFired | shooter u8, bullet_id u16, origin x u16, origin y u16, direction u16 (9) |
| 2 | BulletHitWall | bullet_id u16, x u16, y u16, face u8 (0 N, 1 E, 2 S, 3 W) (7) |
| 3 | BulletHitSoldier | bullet_id u16, target u8, x u16, y u16, damage u8, quality u8 (q×255), critical u8 (10) |
| 4 | BulletExpired | bullet_id u16 (2) |
| 5 | Kill | killer u8, victim u8, friendly u8 (3) |
| 6 | ReloadStart | soldier u8, duration_ms u16 (3) |
| 7 | ReloadEnd | soldier u8, mag u8 (2) |
| 8 | DryFire | soldier u8 (1) |
| 9 | Command | soldier u8, command u8 (1–3), heard_by u32 bitmask (6) |
| 10 | MatchEnd | winner u8 (0, 1, 255 = draw), reason u8 (0 elimination, 1 timeout_count, 2 timeout_hp, 3 draw) (2) |

`sample.cqr` is the golden sample recorded by `scripts/make_sample_replay.sh`;
`sample.summary.json` is the simulator's decoding of it, which the visualizer tests compare against.
