import * as assert from 'assert';
import type * as vscode from 'vscode';

import type { PageRequest, PanelEvent } from '../../src/setup/messages';
import { type SetupHost, SetupPanel } from '../../src/setup/panel';
import { Uri, window } from './support/vscode';

class HostRecorder implements SetupHost {
  readonly requests: PageRequest[] = [];
  readonly post: (event: PanelEvent) => void;

  constructor(post: (event: PanelEvent) => void) {
    this.post = post;
  }

  receive(request: PageRequest): Promise<void> {
    this.requests.push(request);

    return Promise.resolve();
  }
}

describe('SetupPanel', function () {
  let hosts: HostRecorder[];
  let completionCount: number;
  let panel: SetupPanel;

  beforeEach(function () {
    window.panels.length = 0;
    hosts = [];
    completionCount = 0;
    panel = new SetupPanel(
      new Uri('/extension') as unknown as vscode.Uri,
      (post) => {
        const host = new HostRecorder(post);

        hosts.push(host);

        return host;
      },
      () => completionCount++
    );
  });

  afterEach(function () {
    panel.dispose();
  });

  it('should open the setup page in an editor tab', function () {
    panel.show();

    const [tab] = window.panels;

    assert.strictEqual(window.panels.length, 1);
    assert.strictEqual(tab!.viewType, SetupPanel.VIEW);
    assert.strictEqual(tab!.title, 'Grey Hack Setup');
    assert.ok(tab!.webview.html.includes('dist/setup.js'), tab!.webview.html);
  });

  it('should reveal the open tab instead of opening another', function () {
    panel.show();
    panel.show();

    assert.strictEqual(window.panels.length, 1);
    assert.strictEqual(window.panels[0]!.revealCount, 1);
    assert.strictEqual(hosts.length, 1);
  });

  it('should open a new tab with a new session once the tab is closed', function () {
    panel.show();
    window.panels[0]!.dispose();
    panel.show();

    assert.strictEqual(window.panels.length, 2);
    assert.strictEqual(window.panels[1]!.revealCount, 0);
    assert.strictEqual(hosts.length, 2);
  });

  it("should pass the page's requests and the session's events", function () {
    panel.show();

    const [tab] = window.panels;

    tab!.webview.receive({ type: 'ready' });
    hosts[0]!.post({ type: 'progress', message: 'Installing BepInEx' });

    assert.deepStrictEqual(hosts[0]!.requests, [{ type: 'ready' }]);
    assert.deepStrictEqual(tab!.webview.messages, [{ type: 'progress', message: 'Installing BepInEx' }]);
    assert.strictEqual(completionCount, 0);
  });

  it('should report a completion, also after the tab is closed', function () {
    panel.show();

    const [tab] = window.panels;

    hosts[0]!.post({ type: 'completion', message: 'Setup is done.' });
    tab!.dispose();
    hosts[0]!.post({ type: 'completion', message: 'Setup is done.' });

    assert.strictEqual(completionCount, 2);
    assert.strictEqual(tab!.webview.messages.length, 1);
  });

  it('should close the tab when it is disposed', function () {
    panel.show();
    panel.dispose();

    assert.ok(window.panels[0]!.isDisposed);
  });
});
