import { describe, expect, it } from 'vitest';
import { traceUrbanRiver } from '../../src/game/map/urban/traceUrbanRiver';

describe('Urban river map overlay', () => {
  it('traces the surveyed north bank and returns along the south bank', () => {
    const commands: (string | [string, number, number])[] = [];
    const context = {
      beginPath: () => commands.push('begin'),
      moveTo: (x: number, y: number) => commands.push(['move', x, y]),
      lineTo: (x: number, y: number) => commands.push(['line', x, y]),
      closePath: () => commands.push('close'),
    };
    traceUrbanRiver(context, {
      stage: 0,
      sections: [{ x: -50, north: 12, south: 35 }, { x: 50, north: -20, south: -5 }],
    }, x => x + 50, z => z + 50);
    expect(commands).toEqual([
      'begin', ['move', 0, 62], ['line', 100, 30],
      ['line', 100, 45], ['line', 0, 85], 'close',
    ]);
  });
});
