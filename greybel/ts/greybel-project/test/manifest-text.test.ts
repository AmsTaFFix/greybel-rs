import { describe, expect, test } from 'vitest';

import { ManifestError, ManifestText, ProfileChain, ProfileError } from '../src/index.js';

function readManifestError(text: string): ManifestError {
  try {
    new ManifestText(text).read();
  } catch (error) {
    if (error instanceof ManifestError) return error;
    throw error;
  }

  throw new Error('the text was read');
}

describe('ManifestText', () => {
  test('should name an unknown setting and where it is', () => {
    const error = readManifestError('{\n  "build": {\n    "installers": {}\n  }\n}');

    expect(error.message).toBe("`build.installers` at line 3, column 5: `installers` isn't a field of `BuildSettings`");
    expect([error.line, error.column]).toEqual([3, 5]);
  });

  test('should name a value that is no member', () => {
    const error = readManifestError('{ "build": { "mode": "uglify" } }');

    expect(error.message).toBe(
      "`build.mode` at line 1, column 22: `uglify` isn't a member of `BuildMode`; the members are `Default`, `Uglify`, `Beautify`"
    );
    expect([error.line, error.column]).toEqual([1, 22]);
  });

  test('should reject a value below a minimum and a value of another type', () => {
    expect(readManifestError('{ "run": { "lineLimits": { "textPerLine": 0 } } }').message).toBe(
      '`run.lineLimits.textPerLine` at line 1, column 43: below the minimum of 1'
    );
    expect(readManifestError('{ "run": { "memoryLimit": "1" } }').message).toBe(
      '`run.memoryLimit` at line 1, column 27: expected a number, not a string'
    );
  });

  test('should report text that is not JSON at its position', () => {
    const error = readManifestError('{\n  "entries": [ }');

    expect([error.line, error.column]).toEqual([2, 16]);
  });

  test('should report a profile setting of another type where it is', () => {
    const error = readManifestError('{\n  "profiles": {\n    "a": { "build": { "mode": 1 } }\n  }\n}');

    expect(error.message).toBe('`profiles.a.build.mode` at line 3, column 31: expected a string, not a number');
    expect([error.line, error.column]).toEqual([3, 31]);
  });

  test('should reject diagnostic codes and syntax features it does not know at their name', () => {
    const code = readManifestError('{ "diagnostics": {\n  "not-a-code": "error" } }');

    expect(code.message).toBe(
      "`diagnostics.not-a-code` at line 2, column 3: `not-a-code` isn't a member of `DiagnosticCode`"
    );
    expect([code.line, code.column]).toEqual([2, 3]);
    expect(readManifestError('{ "syntax": { "not-a-feature": false } }').message).toBe(
      "`syntax.not-a-feature` at line 1, column 15: `not-a-feature` isn't a member of `SyntaxFeature`"
    );
  });

  test('should throw for an unknown profile and a cycle', () => {
    const manifest = new ManifestText('{ "profiles": { "a": {} } }').read();

    expect(() => new ProfileChain(manifest, 'missing').apply()).toThrow(
      new ProfileError('the project has no profile "missing"')
    );
    expect(() =>
      new ManifestText('{ "profiles": { "a": { "extends": "b" }, "b": { "extends": "a" } } }').read()
    ).toThrow(new ManifestError('the profiles extend each other in a cycle: a -> b -> a'));
  });
});
