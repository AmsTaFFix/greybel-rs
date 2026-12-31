import '@vscode/codicons/dist/codicon.css';
import '../../webview/ui/theme.css';
import '../../webview/ui/base.css';
import './style.css';

import { render } from 'preact';

import { WebviewChannel } from '../../webview/channel';
import { SetupPage } from './page';

const root = document.getElementById('setup')!;

root.replaceChildren();
render(<SetupPage channel={new WebviewChannel()} />, root);
