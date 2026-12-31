import { describe, expect, it } from 'vitest';

import { FeatureSwitches, LanguageServerSection, LanguageServerSettings, ManifestText } from '../src/index.js';

describe('LanguageServerSection', () => {
  it("should write the source settings of a greybel.json and the server's switches", () => {
    const manifest = new ManifestText('{ "extensions": ["src"], "strictMode": true }').read();
    const settings = new LanguageServerSettings({
      source: manifest.source,
      features: new FeatureSwitches({ diagnostics: false })
    });

    expect(LanguageServerSection.createValue(settings)).toMatchObject({
      source: { extensions: ['src'], strictMode: true, exclude: '**/{node_modules,.*}/**' },
      features: { formatting: true, diagnostics: false },
      inlayHints: { variableTypes: true }
    });
  });
});
