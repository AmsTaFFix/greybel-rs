import { Build, TranspileMode } from 'greybel-builder';
import { Environment, Launch, PROFILE_FUNCTIONS, TerminalArea } from 'greybel-runtime';
import { describe, expect, test } from 'vitest';
import { URI, Utils } from 'vscode-uri';

import { BaseManifest, BuildMode, Manifest, Project } from '../src/index.js';

const root = URI.parse('file:///project');

function openProject(text: string, files: Readonly<Record<string, string>> = {}): Promise<Project> {
  const read = (uri: URI) =>
    Promise.resolve(uri.path === '/project/greybel.json' ? text : files[uri.path.slice('/project/'.length)]);

  return Project.open(Utils.joinPath(root, 'main.src'), { folder: URI.parse('file:///elsewhere'), read });
}

describe('Project', () => {
  test('should list the greybel.json files above a document, nearest first', () => {
    expect(Project.listLocations(URI.parse('file:///a/b/main.src')).map(String)).toEqual([
      'file:///a/b/greybel.json',
      'file:///a/greybel.json',
      'file:///greybel.json'
    ]);
  });

  test('should resolve relative entries from the folder of greybel.json and take absolute ones as they are', async () => {
    const subject = await openProject('{ "entries": ["src/main.src", "/abs.src"] }');

    expect(subject.getEntries().map(String)).toEqual(['file:///project/src/main.src', 'file:///abs.src']);
  });

  test('should build as greybel-project in Rust does', async () => {
    const subject = await openProject(
      '{ "strictMode": true, "syntax": { "ternary": false }, "format": { "indentation": "Whitespace" }, ' +
        '"build": { "mode": "Beautify", "outputName": "out", "excludedNamespaces": ["x"], ' +
        '"installer": { "active": false }, "split": { "active": true, "maxChars": 120000 }, ' +
        '"deploy": { "allowImport": true }, ' +
        '"variables": { "files": ["a.env"], "values": { "B": "2" } } } }',
      { 'a.env': 'A=1\nB=1' }
    );
    const build = subject.createBuild([Utils.joinPath(root, 'main.src')], { deployPort: 7777 });

    expect(build).toBeInstanceOf(Build);
    expect(build.entries).toEqual(['file:///project/main.src']);
    expect(build.root).toBe('file:///project');
    expect(build.outputName).toBe('out');
    expect(build.ingameDirectory).toBe('/root/');
    expect(build.installerLength).toBeUndefined();
    expect(build.split?.maxChars).toBe(120000);
    expect(build.autoCompile?.allowImport).toBe(true);
    expect(build.deployPort).toBe(7777);
    expect(build.transpile.strictMode).toBe(true);
    expect(build.transpile.variables).toEqual({ A: '1', B: '2' });
    expect(subject.getOutputFolder().toString()).toBe('file:///project/build');
    expect(build.transpile.nameExclusions).toEqual(['x']);
    expect(build.transpile.syntaxExclusions).toEqual(['ternary']);
    expect(build.transpile.mode).toEqual(
      new TranspileMode.Beautify({ retainParentheses: false, indentationSpaces: 2 })
    );
  });

  test('should launch as greybel-project in Rust does', async () => {
    const subject = await openProject(
      '{ "run": { "seed": "s", "params": ["a"], "user": "Root", "lineLimits": { "textPerLine": 80 }, ' +
        '"keyReleaseDelay": 150 } }'
    );
    const launch = subject.createLaunch(Utils.joinPath(root, 'main.src'), subject.createEnvironment(), {
      debug: true,
      profileFlags: PROFILE_FUNCTIONS,
      terminalSize: { width: 640, height: 360 }
    });

    expect(launch).toBeInstanceOf(Launch);
    expect(launch.params).toEqual(['a']);
    expect(launch.debug).toBe(true);
    expect(launch.profile).toBe(PROFILE_FUNCTIONS);
    expect(launch.terminalSize).toEqual(new TerminalArea({ width: 640, height: 360 }));
    expect(launch.programName).toBe('myprogram');
    expect(launch.keyReleaseDelay).toBe(150);
    expect(launch.environment).toBeInstanceOf(Environment.Mock);
    expect((launch.environment as Environment.Mock).seed).toBe('s');
    expect(subject.createEnvironment(7777)).toBeInstanceOf(Environment.Game);
    expect(subject.lineLimits).toEqual({ textPerLine: 80, tagsPerLine: undefined });
  });

  test('should take the opening folder for absolute imports without greybel.json', async () => {
    const folder = URI.parse('file:///w');
    const subject = await Project.open(URI.parse('file:///w/src/main.src'), {
      folder,
      read: () => Promise.resolve(undefined)
    });

    expect(subject.root).toBeUndefined();
    expect(subject.createLaunch(Utils.joinPath(folder, 'main.src'), subject.createEnvironment()).root).toBe(
      'file:///w'
    );
  });

  test('should apply the profile it is opened with and name the file when the profile is missing', async () => {
    const text = '{ "profiles": { "fast": { "build": { "mode": "Uglify" } } } }';
    const read = (uri: URI) => Promise.resolve(uri.path === '/project/greybel.json' ? text : undefined);
    const document = Utils.joinPath(root, 'main.src');

    expect((await Project.open(document, { folder: root, read, profile: 'fast' })).manifest.build.mode).toBe(
      BuildMode.Uglify
    );
    await expect(Project.open(document, { folder: root, read, profile: 'slow' })).rejects.toThrow(
      'file:///project/greybel.json: the project has no profile "slow"'
    );
  });
});

describe('BaseManifest', () => {
  test('should prefer main and otherwise take the only source file', () => {
    expect(BaseManifest.detectEntry(['lib.src', 'main.gs', 'notes.txt'])).toBe('main.gs');
    expect(BaseManifest.detectEntry(['tool.src', 'notes.txt'])).toBe('tool.src');
    expect(BaseManifest.detectEntry(['a.src', 'b.src'])).toBeUndefined();
  });

  test('should write its entries and seed', () => {
    const text = new BaseManifest(['main.src']).getText();

    expect(JSON.parse(text)).toEqual({ entries: ['main.src'], run: { seed: new Manifest({}).run.seed } });
    expect(text.endsWith('}\n')).toBe(true);
  });
});
