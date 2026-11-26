import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { columns, parseGenerations, smooth } from '../../src/ui/runData';

const text = readFileSync(resolve(__dirname, '../../public/runs/quick_test/generations.jsonl'), 'utf8');

describe('dashboard run data', () => {
  it('parses generations.jsonl and tolerates a partial last line', () => {
    const rows = parseGenerations(text + '{"generation": 99');
    expect(rows.length).toBe(600);
    expect(rows[0].generation).toBe(0);
    const c = columns(rows);
    expect(c.gen.length).toBe(600);
    expect(c.vsBaseline[0]).toBe(0);
    expect(c.vsBaseline[1]).toBeNull();
  });
  it('smooths while keeping gaps', () => {
    expect(smooth([1, null, 3, null, 5], 3)).toEqual([1, null, 2, null, 4]);
  });
});
