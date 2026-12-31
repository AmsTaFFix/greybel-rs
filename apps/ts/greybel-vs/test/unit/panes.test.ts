import * as assert from 'assert';

import { PaneLayout } from '../../src/overview/webview/pane-layout';
import { PANES } from '../../src/overview/webview/panes';

describe('PANES', function () {
  it('should have one component for each pane, in the layout order', function () {
    assert.deepStrictEqual(Object.keys(PANES), PaneLayout.ORDER);
    assert.ok(Object.values(PANES).every((component) => typeof component === 'function'));
  });
});
