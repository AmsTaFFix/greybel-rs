import { LSPPlugin } from '@codemirror/lsp-client';
import { RangeSetBuilder, StateEffect, StateField, type Extension, type Text } from '@codemirror/state';
import { Decoration, EditorView, ViewPlugin, type DecorationSet, type ViewUpdate } from '@codemirror/view';

const DELAY = 150;

interface SemanticTokenResponse {
  readonly data: readonly number[];
}

interface SemanticTokensLegend {
  readonly tokenTypes: readonly string[];
  readonly tokenModifiers?: readonly string[];
}

/** Matches Grey Hack's code editor. */
const BRACKET_DEPTH_COUNT = 6;

const BRACKET_KINDS = [
  { name: 'paren', openCharacter: '(', closeCharacter: ')' },
  { name: 'square', openCharacter: '[', closeCharacter: ']' }
] as const;

export class SemanticTokenHighlighter {
  readonly #setTokens = StateEffect.define<DecorationSet>();
  readonly #field = StateField.define<DecorationSet>({
    create: () => Decoration.none,
    update: (tokens, transaction) => {
      let nextTokens = tokens.map(transaction.changes);

      for (const effect of transaction.effects) {
        if (!effect.is(this.#setTokens)) continue;
        nextTokens = effect.value;
      }

      return nextTokens;
    },
    provide: (field) => EditorView.decorations.from(field)
  });

  createExtension(): Extension {
    const highlighter = this;

    return [
      this.#field,
      ViewPlugin.fromClass(
        class {
          #timer: ReturnType<typeof setTimeout> | undefined;
          #isInactive = false;

          constructor(view: EditorView) {
            this.#schedule(view);
          }

          update(update: ViewUpdate): void {
            if (!update.docChanged) return;
            this.#schedule(update.view);
          }

          destroy(): void {
            this.#isInactive = true;
            clearTimeout(this.#timer);
          }

          #schedule(view: EditorView): void {
            clearTimeout(this.#timer);
            this.#timer = setTimeout(() => void this.#request(view), DELAY);
          }

          async #request(view: EditorView): Promise<void> {
            const plugin = LSPPlugin.get(view);

            if (plugin === null) return;
            await plugin.client.initializing;

            const provider = plugin.client.serverCapabilities?.semanticTokensProvider as
              { readonly legend: SemanticTokensLegend } | undefined;

            if (provider === undefined || this.#isInactive) return;
            plugin.client.sync();

            const doc = view.state.doc;
            const tokens = await plugin.client
              .request<unknown, SemanticTokenResponse | null>('textDocument/semanticTokens/full', {
                textDocument: { uri: plugin.uri }
              })
              .catch(() => null);

            if (tokens === null || this.#isInactive || view.state.doc !== doc) return;
            view.dispatch({
              effects: highlighter.#setTokens.of(highlighter.#createMarks(tokens.data, provider.legend, plugin, doc))
            });
          }
        }
      )
    ];
  }

  #createMarks(data: readonly number[], legend: SemanticTokensLegend, plugin: LSPPlugin, doc: Text): DecorationSet {
    const builder = new RangeSetBuilder<Decoration>();
    const libraryBit = 1 << (legend.tokenModifiers ?? []).indexOf('defaultLibrary');
    const depths = new Map<string, number>(BRACKET_KINDS.map((bracketKind) => [bracketKind.name, 0]));
    let line = 0;
    let character = 0;

    for (let index = 0; index + 4 < data.length; index += 5) {
      const deltaLine = data[index]!;
      const deltaStart = data[index + 1]!;

      line += deltaLine;
      character = deltaLine === 0 ? character + deltaStart : deltaStart;

      const startOffset = plugin.fromPosition({ line, character }, doc);
      const endOffset = plugin.fromPosition({ line, character: character + data[index + 2]! }, doc);
      const tokenType = legend.tokenTypes[data[index + 3]!];

      if (tokenType === undefined || endOffset <= startOffset) continue;

      const classes = [`cm-token-${tokenType}`];

      if (libraryBit > 0 && (data[index + 4]! & libraryBit) !== 0) classes.push('cm-token-default-library');
      if (tokenType === 'punctuator')
        classes.push(...this.#getBracketClasses(doc.sliceString(startOffset, endOffset), depths));
      builder.add(startOffset, endOffset, Decoration.mark({ class: classes.join(' ') }));
    }

    return builder.finish();
  }

  #getBracketClasses(text: string, depths: Map<string, number>): string[] {
    const bracketKind = BRACKET_KINDS.find(
      (candidate) => text === candidate.openCharacter || text === candidate.closeCharacter
    );

    if (bracketKind === undefined) return text === ':' ? ['cm-token-colon'] : [];

    const depth = depths.get(bracketKind.name)! + (text === bracketKind.openCharacter ? 1 : 0);

    depths.set(bracketKind.name, text === bracketKind.closeCharacter ? depth - 1 : depth);

    return depth < 1 ? ['cm-bracket-unmatched'] : [`cm-${bracketKind.name}-${((depth - 1) % BRACKET_DEPTH_COUNT) + 1}`];
  }
}
