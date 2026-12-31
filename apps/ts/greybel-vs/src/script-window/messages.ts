import type { GuiEvent } from 'greybel-io-web';
import type { WindowAction } from 'greyhack-script-window-web';

export interface WindowDescription {
  readonly isShown: boolean;
  readonly dump: string;
}

export type PanelMessage =
  /** `message` is binary `ApplyGuiOps`. */
  | { readonly type: 'apply'; readonly message: Uint8Array }
  | { readonly type: 'perform'; readonly request: number; readonly action: WindowAction }
  | { readonly type: 'readDescription'; readonly request: number };

export type PageMessage =
  | { readonly type: 'ready' }
  /** After the window's spacing and de-duplication. */
  | { readonly type: 'event'; readonly event: GuiEvent.Fields }
  /** A closed tab sends the last values with its `close`. */
  | { readonly type: 'values'; readonly values: Record<string, string> }
  | { readonly type: 'result'; readonly request: number; readonly refusal: string | null }
  | { readonly type: 'description'; readonly request: number; readonly description: WindowDescription }
  | { readonly type: 'failure'; readonly message: string };
