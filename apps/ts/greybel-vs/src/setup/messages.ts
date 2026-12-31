import type { WebviewChannel } from '../webview/channel';
import type { SetupForm } from './plan';

export type FileTarget = 'bepinexZip' | 'hookAssembly';

export type PageRequest =
  | { readonly type: 'ready' }
  | { readonly type: 'locate' }
  | { readonly type: 'chooseFolder' }
  | { readonly type: 'chooseFile'; readonly target: FileTarget }
  | { readonly type: 'checkPort'; readonly port: number }
  | { readonly type: 'copy'; readonly text: string }
  | { readonly type: 'apply'; readonly form: SetupForm };

export interface SetupState {
  readonly reportText: string | null;
  readonly locateFailure: string | null;
  readonly settingPort: number;
  readonly platform: string;
  readonly hasFormReset: boolean;
}

export type PanelEvent =
  | { readonly type: 'state'; readonly state: SetupState }
  | { readonly type: 'file'; readonly target: FileTarget; readonly path: string }
  | { readonly type: 'portUsage'; readonly port: number; readonly isInUse: boolean }
  | { readonly type: 'progress'; readonly message: string }
  | { readonly type: 'completion'; readonly message: string }
  | { readonly type: 'failure'; readonly message: string };

export type SetupChannel = WebviewChannel<PageRequest, PanelEvent>;
