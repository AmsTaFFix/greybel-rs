/** A rectangle in window units, from the dialog's top left corner. */
export interface Rect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

/** `#RRGGBBAA`. */
export type Rgba = string;

export interface Padding {
  readonly left: number;
  readonly right: number;
  readonly top: number;
  readonly bottom: number;
}

/** TextMesh Pro settings. */
export interface TextStyle {
  readonly font: string;
  readonly size: number;
  readonly color: Rgba;
  readonly isBold: boolean;
  readonly isItalic: boolean;
  readonly alignment: 'left' | 'center' | 'right' | 'justified';
  readonly verticalAlignment: 'top' | 'middle' | 'bottom' | 'baseline' | 'geometry' | 'capline';
  readonly isWrapping: boolean;
  readonly isRichText: boolean;
  readonly margin: Padding;
  /** A legacy `Text`'s dynamic font, whose glyph bitmaps the core draws the text with. */
  readonly bitmapFont?: string;
}

export type DisplayItem =
  | { readonly type: 'fill'; readonly rect: Rect; readonly color: Rgba; readonly clip: Rect | null }
  | {
      readonly type: 'sprite';
      readonly rect: Rect;
      readonly sprite: string;
      readonly isSliced: boolean;
      readonly color: Rgba;
      readonly clip: Rect | null;
    }
  | {
      readonly type: 'text';
      readonly rect: Rect;
      readonly text: string;
      readonly style: TextStyle;
      readonly clip: Rect | null;
    };

export type HitPart =
  | { readonly kind: 'close' | 'minimize' | 'maximize' | 'title' | 'body' | 'blocker' }
  | { readonly kind: 'widget'; readonly id: string }
  | { readonly kind: 'listItem' | 'popupItem'; readonly id: string; readonly index: number };

export interface HitRegion {
  readonly rect: Rect;
  readonly part: HitPart;
}

export interface EditorOverlay {
  readonly id: string;
  /** The text's rectangle, scrolled. */
  readonly rect: Rect;
  /** The text viewport's mask. */
  readonly clip: Rect;
  readonly text: string;
  /** The caret and the selection's other end, in characters. */
  readonly caret: number;
  readonly anchor: number;
  readonly isPassword: boolean;
  readonly isMultiline: boolean;
  /** 0 is none. */
  readonly characterLimit: number;
  readonly style: TextStyle;
  readonly caretColor: Rgba;
  readonly caretWidth: number;
  readonly selectionColor: Rgba;
}

export interface DisplayList {
  readonly width: number;
  readonly height: number;
  /** Includes the dialog glow. */
  readonly bounds: Rect;
  readonly items: readonly DisplayItem[];
  /** The last region containing a point is on top. */
  readonly regions: readonly HitRegion[];
  /** The focus chain's ids in Tab order. */
  readonly focus: readonly string[];
  readonly selection: HitPart | null;
  readonly editor: EditorOverlay | null;
}

export type WindowAction =
  | 'close'
  | { readonly set: { readonly values: readonly (readonly [string, string])[] } }
  | { readonly click: { readonly id: string } }
  | { readonly change: { readonly id: string; readonly value: string | null } }
  | { readonly submit: { readonly id: string; readonly value: string | null } };
