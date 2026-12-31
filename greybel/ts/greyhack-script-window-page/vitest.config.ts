import { mergeConfig } from 'vitest/config';

import { vitest } from '../config.ts';

export default mergeConfig(vitest, { test: { testTimeout: 600_000, hookTimeout: 1_200_000 } });
