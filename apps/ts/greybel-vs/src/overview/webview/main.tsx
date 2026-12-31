import '@vscode/codicons/dist/codicon.css';
import '../../webview/ui/theme.css';
import '../../webview/ui/base.css';
import './overview.css';

import { render } from 'preact';

import { WebviewChannel } from '../../webview/channel';
import { OverviewPage } from './page';

const root = document.getElementById('overview')!;

root.replaceChildren();
render(<OverviewPage channel={new WebviewChannel()} />, root);
