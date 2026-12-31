import { readFileSync } from 'node:fs';

import { Build } from 'greybel-builder';
import { Launch } from 'greybel-runtime';
import { BinaryReader, BinaryWriter } from '@typeport/typecast-binary';
import { describe, expect, test } from 'vitest';
import { URI, Utils } from 'vscode-uri';

import { ManifestText, Project } from '../src/index.js';

interface ManifestCase {
  readonly name: string;
  readonly files: Readonly<Record<string, string>>;
  readonly profile: string | null;
  readonly result: unknown;
}

interface RequestResult {
  readonly build?: string;
  readonly launch?: string;
}

const cases = JSON.parse(
  readFileSync(new URL('./manifest-cases.json', import.meta.url), 'utf8')
) as readonly ManifestCase[];
const folder = URI.parse('file:///project/');

function writeHex(message: Build | Launch): string {
  const writer = new BinaryWriter();

  message.write(writer);

  return Buffer.from(writer.getBytes()).toString('hex');
}

function readBytes(hex: string): BinaryReader {
  return new BinaryReader(Buffer.from(hex, 'hex'));
}

async function readCase({ files, profile }: ManifestCase): Promise<unknown> {
  const read = (uri: URI) =>
    Promise.resolve(uri.path.startsWith('/project/') ? files[uri.path.slice('/project/'.length)] : undefined);

  try {
    const project = await Project.open(Utils.joinPath(folder, 'main.src'), {
      folder,
      read,
      profile: profile ?? undefined
    });

    const entry = Utils.joinPath(folder, 'main.src');

    return {
      root: project.root?.toString() ?? null,
      manifest: JSON.parse(ManifestText.write(project.manifest)),
      buildVariables: project.buildVariables,
      runVariables: project.runVariables,
      build: writeHex(project.createBuild([entry])),
      launch: writeHex(project.createLaunch(entry, project.createEnvironment()))
    };
  } catch {
    return { error: true };
  }
}

describe('greybel.json cases of greybel-project in Rust', () => {
  test.each(cases)('should read $name as Rust does', async (manifestCase) => {
    expect(await readCase(manifestCase)).toEqual(manifestCase.result);
  });

  // The requests the daemon gets are compared decoded, so a difference names its field.
  test.each(cases.filter(({ result }) => (result as RequestResult).build !== undefined))(
    'should send the build and launch requests of $name as Rust does',
    async (manifestCase) => {
      const { build, launch } = manifestCase.result as RequestResult;
      const actual = (await readCase(manifestCase)) as RequestResult;

      expect(Build.read(readBytes(actual.build!))).toEqual(Build.read(readBytes(build!)));
      expect(Launch.read(readBytes(actual.launch!))).toEqual(Launch.read(readBytes(launch!)));
    }
  );
});
