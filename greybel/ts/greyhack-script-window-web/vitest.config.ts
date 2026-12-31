import { fileURLToPath } from 'node:url';

import { mergeConfig } from 'vitest/config';

import { vitest } from '../config.ts';

export default mergeConfig(vitest, {
  resolve: {
    alias: {
      'page-crates/greyhack-script-window-web': fileURLToPath(new URL('./test/support/crate.ts', import.meta.url))
    }
  }
});
