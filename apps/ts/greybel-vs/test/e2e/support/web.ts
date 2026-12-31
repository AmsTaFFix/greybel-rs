import 'mocha/mocha';

import { TIMEOUT } from './workspace';

export async function run(): Promise<void> {
  // Root hooks such as world-settings.ts's have no suite timeout.
  mocha.setup({ ui: 'bdd', reporter: undefined, timeout: TIMEOUT });
  await import('../language-client.test');
  await import('../manifest.test');
  await import('../preview.test');
  await import('../api-reference.test');
  await import('../debug.test');
  await import('../build.test');
  await import('../project.test');
  await import('../terminal.test');
  await import('../terminal-extension.test');
  await import('../run-features.test');
  await import('../script-window.test');
  await import('../world.test');
  await new Promise<void>((resolve, reject) => {
    mocha.run((failures) => (failures > 0 ? reject(new Error(`${failures} tests failed`)) : resolve()));
  });
}
