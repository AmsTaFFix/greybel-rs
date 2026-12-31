import { afterEach, beforeAll, describe, expect, test } from 'vitest';
import { URI, Utils } from 'vscode-uri';

import { Project } from '../src/index.js';
import { BUILD_TIMEOUT, StdioBuilder } from './support/builder.js';

const folder = URI.parse('file:///project');
const builder = new StdioBuilder();

beforeAll(() => StdioBuilder.compile(), BUILD_TIMEOUT);

afterEach(() => builder.stop());

describe('the build request of greybel.json in the Rust builder', () => {
  test('should build bundled assets into bundle parts and their module', async () => {
    const files = new Map([
      [
        'greybel.json',
        JSON.stringify({
          build: {
            assets: { files: ['data/*.txt'], ingameFolder: 'assets/game', bundle: { module: 'gen/assets.src' } }
          }
        })
      ],
      ['main.src', '#import assets from "gen/assets.src"\nprint(assets.read("data/a.txt"))'],
      ['data/a.txt', '#..#'],
      ['data/b.txt', '#.#']
    ]);
    const uris = [...files].map(([path, text]) => [Utils.joinPath(folder, path).toString(), text] as const);
    const entry = Utils.joinPath(folder, 'main.src');
    const project = await Project.open(entry, {
      folder,
      read: (uri) => Promise.resolve(files.get(uri.path.slice('/project/'.length)))
    });

    const result = await builder.start(uris).send(project.createBuild([entry]));

    expect(result.assets?.map((file) => file.path)).toEqual([
      expect.stringMatching(/^assets\/game\/\.greybel-bundle-\w{5}\.1$/)
    ]);
    expect(result.assets?.[0]?.code).toBe('#..##.#');
    expect(result.modules?.map((file) => file.path)).toEqual(['gen/assets.src']);
  });
});
