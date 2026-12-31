import * as assert from 'assert';
import type { VNode } from 'preact';

import type { DaemonLinkState } from '../../src/daemon/link';
import type { OverviewChannel, OverviewState } from '../../src/overview/messages';
import { DaemonRequirementRow } from '../../src/overview/webview/daemon-status';
import type { PaneProps } from '../../src/overview/webview/panes';
import { GamePane } from '../../src/overview/webview/panes/game/pane';
import { HealthPane } from '../../src/overview/webview/panes/health/pane';
import { SimulatorPane } from '../../src/overview/webview/panes/simulator/pane';

function createOverviewState(daemon: DaemonLinkState): OverviewState {
  return {
    project: null,
    daemon,
    jobs: [],
    game: {
      installText: null,
      installFailure: null,
      session: null,
      sessionFailure: null,
      port: 7777,
      isCheckActive: false
    },
    gameUnavailability: null,
    doctor: { checks: null, failure: null, activeFix: null, progress: null, isCheckActive: false },
    doctorUnavailability: null,
    canInstallNativePrograms: false,
    world: null,
    worldEntries: [],
    actions: []
  };
}

function createPaneProps(daemon: DaemonLinkState): PaneProps {
  return {
    state: createOverviewState(daemon),
    channel: { post: () => {} } as unknown as OverviewChannel,
    toggle: { hasCollapsedBody: false, onToggle: () => {} },
    profiler: { id: null, select: () => {}, show: () => {} }
  };
}

/** Component names of the elements the pane returns, without rendering the components. */
function listElementNames(node: unknown): string[] {
  if (Array.isArray(node)) return node.flatMap(listElementNames);
  if (typeof node !== 'object' || node === null || !('props' in node)) return [];

  const { type, props } = node as VNode<{ children?: unknown }>;
  const name = typeof type === 'function' ? type.name : String(type);

  return [name, ...listElementNames(props.children)];
}

const PANES = { GamePane, HealthPane, SimulatorPane };

describe('the panes that depend on the daemon', function () {
  for (const [name, Pane] of Object.entries(PANES)) {
    it(`should show ${name} as needing the daemon while the daemon failed`, function () {
      const names = listElementNames(Pane(createPaneProps({ kind: 'failed', reason: 'the system blocks it' })));

      assert.ok(names.includes(DaemonRequirementRow.name), names.join(', '));
      assert.ok(!names.some((element) => /^(SessionRow|InstallRows|DoctorRows)$/.test(element)), names.join(', '));
    });

    it(`should show the content of ${name} while the daemon runs or starts`, function () {
      for (const daemon of [{ kind: 'running', port: 41741 }, { kind: 'starting' }] as const) {
        const names = listElementNames(Pane(createPaneProps(daemon)));

        assert.ok(!names.includes(DaemonRequirementRow.name), names.join(', '));
      }
    });
  }

  it('should show the session, the installation and the checks while the daemon runs', function () {
    const props = createPaneProps({ kind: 'running', port: 41741 });

    assert.deepStrictEqual(
      [...listElementNames(GamePane(props)), ...listElementNames(HealthPane(props))].filter((element) =>
        /^(SessionRow|InstallRows|DoctorRows)$/.test(element)
      ),
      ['SessionRow', 'InstallRows', 'DoctorRows']
    );
  });
});
