import { describe, expect, it } from 'vitest';
import { ValueKind } from '@typeport/typedef-core';

import { ListFormat, VsCodeSettingTable } from '../src/index.js';

describe('the greybel-vs settings that mirror greybel.json', () => {
  const settings = new VsCodeSettingTable().getSettings();

  it('should name each setting and the greybel.json value it mirrors', () => {
    expect(settings).toContainEqual(
      expect.objectContaining({ key: 'rootFile', path: ['entries'], format: ListFormat.First })
    );
    expect(settings).toContainEqual(
      expect.objectContaining({ key: 'transpiler.buildType', path: ['build', 'mode'], format: undefined })
    );
    expect(settings).toContainEqual(
      expect.objectContaining({
        key: 'transpiler.installer.maxChars',
        path: ['build', 'installer', 'maxChars'],
        format: undefined
      })
    );
  });

  it('should place the settings of a struct below the section of the field holding it', () => {
    expect(settings).toContainEqual(
      expect.objectContaining({
        key: 'interpreter.lineLimits.textPerLine',
        path: ['run', 'lineLimits', 'textPerLine'],
        format: undefined
      })
    );
  });

  it('should carry the type of each value', () => {
    expect(settings.find((setting) => setting.key === 'syntax')?.type.kind).toBe(ValueKind.Record);
  });

  it('should name every setting once', () => {
    const keys = settings.map((setting) => setting.key);

    expect(new Set(keys).size).toBe(keys.length);
  });
});
