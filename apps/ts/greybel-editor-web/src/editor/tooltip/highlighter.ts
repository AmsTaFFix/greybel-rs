import { StreamLanguage, type Language } from '@codemirror/language';

import { CodeTokenizer } from './code-tokenizer.js';
import { SIGNATURE_LANGUAGE, SignatureTokenizer } from './signature-tokenizer.js';

const CODE_LANGUAGES = ['greyscript', 'miniscript', 'greybel'];

export class TooltipHighlighter {
  readonly #codeLanguage: Language;
  readonly #signatureLanguage: Language;

  constructor() {
    const codeTokenizer = new CodeTokenizer();

    this.#codeLanguage = StreamLanguage.define(codeTokenizer);
    this.#signatureLanguage = StreamLanguage.define(new SignatureTokenizer(codeTokenizer));
  }

  findLanguage(name: string): Language | null {
    if (name === SIGNATURE_LANGUAGE) return this.#signatureLanguage;

    return CODE_LANGUAGES.includes(name) ? this.#codeLanguage : null;
  }
}
