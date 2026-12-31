import * as endpoints from './endpoints.generated.js';

const ENDPOINTS: Readonly<Record<string, string>> = endpoints;

export class EndpointHtml {
  static readonly #PLACEHOLDER = /%([A-Z][A-Z0-9_]*)%/g;

  static replace(html: string): string {
    return html.replace(EndpointHtml.#PLACEHOLDER, (placeholder, name: string) =>
      Object.hasOwn(ENDPOINTS, name) ? ENDPOINTS[name] : placeholder
    );
  }

  /** Must run before Vite's environment substitution. */
  static createVitePlugin() {
    return {
      name: 'greybel-endpoints',
      transformIndexHtml: { order: 'pre' as const, handler: (html: string) => EndpointHtml.replace(html) }
    };
  }
}
