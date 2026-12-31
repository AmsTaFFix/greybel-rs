import * as assert from 'assert';

import type { JobRecord } from '../../src/jobs/job';
import type { DoctorCheck, OverviewState } from '../../src/overview/messages';
import { PaneLayout } from '../../src/overview/webview/pane-layout';

function createCheck(id: string, state: string): DoctorCheck {
  return {
    id,
    area: 'daemon',
    state,
    title: id,
    detail: '',
    description: null,
    areaDescription: null,
    fix: null,
    manual: null
  };
}

function createState(changes: Partial<OverviewState> = {}): OverviewState {
  return {
    project: null,
    daemon: null,
    jobs: [],
    game: null,
    gameUnavailability: null,
    doctor: null,
    doctorUnavailability: null,
    canInstallNativePrograms: false,
    world: null,
    worldEntries: null,
    actions: [],
    ...changes
  };
}

function createDoctorState(checks: readonly DoctorCheck[]): Partial<OverviewState> {
  return {
    doctor: { checks, failure: null, activeFix: null, progress: null, isCheckActive: false }
  };
}

const JOB_WITH_PROFILE = { id: 1, profile: { functions: [] } } as unknown as JobRecord;

describe('PaneLayout', function () {
  it('should list Project, Jobs, Grey Hack, Simulator and Health without a profiled run', function () {
    assert.deepStrictEqual(PaneLayout.listPanes(createState()), ['project', 'jobs', 'game', 'simulator', 'health']);
  });

  it('should list the Profiler after Jobs once a profiled run exists', function () {
    assert.deepStrictEqual(PaneLayout.listPanes(createState({ jobs: [JOB_WITH_PROFILE] })), [
      'project',
      'jobs',
      'profiler',
      'game',
      'simulator',
      'health'
    ]);
  });

  it('should collapse only Simulator and Health by default', function () {
    const layout = new PaneLayout();
    const collapseChoices = PaneLayout.listPanes(createState({ jobs: [JOB_WITH_PROFILE] })).filter((pane) =>
      layout.isCollapsed(pane)
    );

    assert.deepStrictEqual(collapseChoices, ['simulator', 'health']);
  });

  it("should keep the user's choices over the defaults through the view state", function () {
    const layout = PaneLayout.read(new PaneLayout().toggle('simulator').toggle('jobs').createViewState());

    assert.strictEqual(layout.isCollapsed('simulator'), false);
    assert.strictEqual(layout.isCollapsed('jobs'), true);
    assert.strictEqual(layout.toggle('jobs').isCollapsed('jobs'), false);
  });

  it('should expand the Profiler to show a profile', function () {
    const layout = new PaneLayout().toggle('profiler');

    assert.strictEqual(layout.isCollapsed('profiler'), true);
    assert.strictEqual(layout.expand('profiler').isCollapsed('profiler'), false);
  });

  it('should ignore an unknown view state', function () {
    const layout = PaneLayout.read({ collapseChoices: ['project', 'actions', 3], healthProblems: 'daemon' });

    assert.deepStrictEqual(layout.createViewState(), {
      collapseChoices: ['project'],
      expandChoices: [],
      healthProblems: []
    });
    assert.strictEqual(PaneLayout.read(undefined).isCollapsed('health'), true);
  });

  it('should list the checks that report a problem as health problems', function () {
    const state = createState(
      createDoctorState([createCheck('daemon', 'problem'), createCheck('hook', 'warning'), createCheck('game', 'ok')])
    );

    assert.deepStrictEqual(PaneLayout.listHealthProblems(state), ['daemon']);
  });

  it('should count missing programs that can be installed as a health problem', function () {
    assert.deepStrictEqual(PaneLayout.listHealthProblems(createState({ canInstallNativePrograms: true })), [
      'programs'
    ]);
    assert.deepStrictEqual(PaneLayout.listHealthProblems(createState()), []);
  });

  it('should expand Health while a check reports a problem', function () {
    const layout = new PaneLayout().updateHealthProblems(['daemon']);

    assert.strictEqual(layout.isCollapsed('health'), false);
    assert.strictEqual(layout.updateHealthProblems([]).isCollapsed('health'), true);
  });

  it('should expand Health that the user collapsed when a new problem appears', function () {
    const layout = new PaneLayout().updateHealthProblems(['daemon']).toggle('health');

    assert.strictEqual(layout.isCollapsed('health'), true);
    assert.strictEqual(layout.updateHealthProblems(['daemon']), layout);
    assert.strictEqual(PaneLayout.read(layout.createViewState()).isCollapsed('health'), true);
    assert.strictEqual(layout.updateHealthProblems(['daemon', 'hook']).isCollapsed('health'), false);
  });

  it('should keep Health that the user expanded when its problems are fixed', function () {
    const layout = new PaneLayout().toggle('health').updateHealthProblems(['daemon']).updateHealthProblems([]);

    assert.strictEqual(layout.isCollapsed('health'), false);
  });
});
