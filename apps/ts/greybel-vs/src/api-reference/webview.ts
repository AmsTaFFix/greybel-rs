import { openApiReference } from 'greybel-api-reference-web';
import { DOCUMENTATION_SITE } from 'greybel-endpoints';

import { ExtensionTarget } from '../webview/extension-target';
import { getVsCodeApi } from '../webview/vscode-api';
import { loadPageWasm } from '../webview/wasm';

interface PageState {
  readonly excludedTags?: readonly string[];
}

const vscode = getVsCodeApi();
const state = (vscode.getState() ?? {}) as PageState;

openApiReference(document.getElementById('reference')!, {
  wasm: loadPageWasm(),
  editor: new ExtensionTarget(vscode),
  documentationUrl: DOCUMENTATION_SITE,
  excludedTags: state.excludedTags,
  onExcludedTagsChange: (excludedTags) => vscode.setState({ excludedTags } satisfies PageState)
});
