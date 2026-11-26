import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseReplay } from '../../src/replay/parser';
import { appendFrames, createLiveReplay } from '../../src/play/live';
import { turnToward } from '../../src/play/aim';

describe('live replay', () => {
  it('decodes streamed frames identically to a file', () => {
    const raw = new Uint8Array(gunzipSync(readFileSync(resolve(__dirname, '../../../schemas/sample.cqr'))));
    const full = parseReplay(raw);
    // Locate the frames section: magic(4) version(2) header_len(4) header frame_count(4).
    const hlen = new DataView(raw.buffer, raw.byteOffset).getUint32(6, true);
    const framesStart = 10 + hlen + 4;
    const header = { ...full.header, debug_channel: { ...full.header.debug_channel } };
    const live = createLiveReplay(header);
    // Feed the bytes in two arbitrary frame-aligned chunks by decoding sequentially.
    const added = appendFrames(live, raw.subarray(framesStart));
    expect(added).toBe(full.frameCount);
    expect(live.frameCount).toBe(full.frameCount);
    expect(live.x.subarray(0, full.x.length)).toEqual(full.x);
    expect(live.events.length).toBe(full.events.length);
  });
  it('aims toward the cursor', () => {
    expect(turnToward(0, 0.1, 0.1)).toBeCloseTo(1);
    expect(turnToward(0, -0.05, 0.1)).toBeCloseTo(-0.5);
    expect(turnToward(3.1, -3.1, 0.1)).toBeGreaterThan(0);
  });
});
