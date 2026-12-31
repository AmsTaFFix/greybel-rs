// Stale files in out shadow folder modules of the same name.
const { rmSync } = require('node:fs');
const { join } = require('node:path');

rmSync(join(__dirname, '..', 'out'), { recursive: true, force: true });
rmSync(join(__dirname, '..', 'dist'), { recursive: true, force: true });
