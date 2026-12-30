import { describe, expect, it } from 'vitest';
import { RequestSequencer } from '../services/errors';

describe('RequestSequencer', () => {
  it('discards a slower first request after a newer request starts', async () => {
    const sequencer = new RequestSequencer();
    let releaseFirst: (() => void) | undefined;
    const first = sequencer.run(async () => new Promise<string>((resolve) => { releaseFirst = () => resolve('first'); }));
    const second = sequencer.run(async () => 'second');
    expect(await second).toBe('second');
    releaseFirst?.();
    expect(await first).toBeUndefined();
  });

  it('propagates cancellation through the signal', () => {
    const sequencer = new RequestSequencer();
    const request = sequencer.begin();
    expect(request.signal.aborted).toBe(false);
    sequencer.cancel();
    expect(request.signal.aborted).toBe(true);
    expect(sequencer.isCurrent(request.sequence)).toBe(false);
  });
});

