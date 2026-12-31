import type { EditorOverlay, Rect } from './display-list.js';
import type { FontFileReader } from './core.js';

const FIELD_CLASS = 'greyhack-script-window-editor';

/** The selection colour comes from the style numbers through a custom property, as `::selection` can't be inline. */
const SELECTION_RULE = `.${FIELD_CLASS}::selection { background: var(--selection-color); }`;

type NativeField = HTMLInputElement | HTMLTextAreaElement;

export interface NativeEditorListener {
  onInput(id: string, text: string): void;
}

export class NativeEditor {
  readonly #clip: HTMLDivElement;
  readonly #listener: NativeEditorListener;
  readonly #fonts: FontLoader;
  #field: NativeField | undefined;
  #editor: EditorOverlay | undefined;

  constructor(host: HTMLElement, readFontFile: FontFileReader, listener: NativeEditorListener) {
    const document = host.ownerDocument;

    this.#clip = document.createElement('div');
    this.#clip.style.cssText = 'position:absolute;overflow:hidden;display:none';
    host.append(this.#clip);
    this.#listener = listener;
    this.#fonts = new FontLoader(document, readFontFile);
    NativeEditor.#addSelectionRule(document);
  }

  get field(): NativeField | undefined {
    return this.#field;
  }

  get editor(): EditorOverlay | undefined {
    return this.#editor;
  }

  /** `scale` is CSS pixels per window unit. */
  update(editor: EditorOverlay | null, bounds: Rect, scale: number): void {
    if (editor === null) {
      this.remove();

      return;
    }

    const previous = this.#editor;
    const isNew =
      this.#field === undefined ||
      previous?.id !== editor.id ||
      previous.isMultiline !== editor.isMultiline ||
      previous.isPassword !== editor.isPassword;

    if (isNew) this.#create(editor);

    const field = this.#field!;

    this.#editor = editor;
    this.#place(field, editor, bounds, scale);

    if (field.value !== editor.text) field.value = editor.text;

    if (!isNew) return;

    field.focus({ preventScroll: true });
    field.setSelectionRange(
      Math.min(editor.anchor, editor.caret),
      Math.max(editor.anchor, editor.caret),
      editor.caret < editor.anchor ? 'backward' : 'forward'
    );
  }

  remove(): void {
    this.#field?.remove();
    this.#field = undefined;
    this.#editor = undefined;
    this.#clip.style.display = 'none';
  }

  #create(editor: EditorOverlay): void {
    const document = this.#clip.ownerDocument;
    const field = editor.isMultiline ? document.createElement('textarea') : document.createElement('input');

    this.#field?.remove();

    if (field instanceof HTMLInputElement) field.type = editor.isPassword ? 'password' : 'text';
    field.className = FIELD_CLASS;
    field.spellcheck = false;
    field.autocomplete = 'off';
    field.setAttribute('autocapitalize', 'off');
    field.addEventListener('input', () => {
      if (this.#editor === undefined) return;

      this.#listener.onInput(this.#editor.id, field.value);
    });
    this.#clip.replaceChildren(field);
    this.#field = field;
  }

  #place(field: NativeField, editor: EditorOverlay, bounds: Rect, scale: number): void {
    const { clip, rect, style } = editor;
    const toPixels = (value: number): string => `${value * scale}px`;

    Object.assign(this.#clip.style, {
      display: 'block',
      left: toPixels(clip.x - bounds.x),
      top: toPixels(clip.y - bounds.y),
      width: toPixels(clip.width),
      height: toPixels(clip.height)
    });

    field.maxLength = editor.characterLimit > 0 ? editor.characterLimit : 524_288;
    Object.assign(field.style, {
      position: 'absolute',
      boxSizing: 'border-box',
      margin: '0',
      border: '0',
      outline: 'none',
      background: 'transparent',
      resize: 'none',
      overflow: 'hidden',
      left: toPixels(rect.x - clip.x),
      top: toPixels(rect.y - clip.y),
      width: toPixels(rect.width),
      height: toPixels(rect.height),
      padding: [style.margin.top, style.margin.right, style.margin.bottom, style.margin.left].map(toPixels).join(' '),
      fontFamily: `"${this.#fonts.load(style.font)}", sans-serif`,
      fontSize: toPixels(style.size),
      fontWeight: style.isBold ? '700' : '400',
      fontStyle: style.isItalic ? 'italic' : 'normal',
      lineHeight: 'normal',
      textAlign: style.alignment === 'justified' ? 'justify' : style.alignment,
      whiteSpace: style.isWrapping ? 'pre-wrap' : 'pre',
      color: style.color,
      caretColor: editor.caretColor
    });
    field.style.setProperty('--selection-color', editor.selectionColor);
  }

  static #addSelectionRule(document: Document): void {
    if (document.getElementById(FIELD_CLASS) !== null) return;

    const sheet = document.createElement('style');

    sheet.id = FIELD_CLASS;
    sheet.textContent = SELECTION_RULE;
    document.head.append(sheet);
  }
}

class FontLoader {
  readonly #document: Document;
  readonly #readFontFile: FontFileReader;
  readonly #fonts = new Set<string>();

  constructor(document: Document, readFontFile: FontFileReader) {
    this.#document = document;
    this.#readFontFile = readFontFile;
  }

  load(font: string): string {
    if (this.#fonts.has(font)) return font;

    this.#fonts.add(font);

    const view = this.#document.defaultView;
    const data = this.#readFontFile(font);

    if (view?.FontFace === undefined || data === undefined) return font;

    const face = new view.FontFace(font, data.slice().buffer, { weight: '100 900' });

    this.#document.fonts.add(face);
    void face.load().catch(() => this.#document.fonts.delete(face));

    return font;
  }
}
