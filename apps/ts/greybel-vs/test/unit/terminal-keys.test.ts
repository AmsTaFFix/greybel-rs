import * as assert from 'assert';

import { Key } from 'greybel-io-web';

import { KeyDecoder } from '../../src/runtime/terminal-keys';

describe('KeyDecoder', () => {
  it('should decode the repeats of arrow keys in one input as arrow keys', () => {
    assert.deepStrictEqual(new KeyDecoder().decodeKeys('\x1b[D\x1b[D\x1b[C\x1b[A\x1b[Bd'), [
      new Key.Left(),
      new Key.Left(),
      new Key.Right(),
      new Key.Up(),
      new Key.Down(),
      new Key.Char({ value: 'd' })
    ]);
  });
});
