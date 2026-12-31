import { describe, expect, it } from 'vitest';

import { EDITOR_SITE, EndpointHtml, LOGO } from '../src/index.js';

describe('EndpointHtml', () => {
  it('should replace the names of constants', () => {
    expect(EndpointHtml.replace('<a href="%EDITOR_SITE%/"><img src="%LOGO%"></a>')).toBe(
      `<a href="${EDITOR_SITE}/"><img src="${LOGO}"></a>`
    );
  });

  it("should keep the names Vite's environment variables use", () => {
    expect(EndpointHtml.replace('%MODE% %2F %HOME_SITE')).toBe('%MODE% %2F %HOME_SITE');
  });

  it('should replace the constants of index.html before Vite does', () => {
    const { transformIndexHtml } = EndpointHtml.createVitePlugin();

    expect(transformIndexHtml.order).toBe('pre');
    expect(transformIndexHtml.handler('%EDITOR_SITE%')).toBe(EDITOR_SITE);
  });
});
