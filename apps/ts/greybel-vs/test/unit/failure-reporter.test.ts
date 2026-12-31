import * as assert from 'assert';
import { Project, ProjectError } from 'greybel-project';
import { URI } from 'vscode-uri';

import { DistinctFailureReporter, ProjectFailureReporter } from '../../src/project/failure-reporter';
import { FileSystemError, window } from './support/vscode';

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

async function openProject(manifest: string): Promise<unknown> {
  try {
    return await Project.open(URI.file('/project/main.src'), {
      folder: URI.file('/project'),
      read: async (uri) => (uri.path === '/project/greybel.json' ? manifest : undefined)
    });
  } catch (error) {
    return error;
  }
}

describe('ProjectFailureReporter', function () {
  beforeEach(function () {
    window.notifications.length = 0;
    window.openDocuments.length = 0;
    window.warningSelection = undefined;
  });

  it('should warn of an invalid greybel.json with a button to its error', async function () {
    ProjectFailureReporter.show("Couldn't run", await openProject('{ "entries": ['));

    assert.deepStrictEqual(window.notifications, [
      {
        severity: 'warning',
        message: "Couldn't run: greybel.json is invalid: line 1, column 15: the input ends before a value",
        items: ['Go to error']
      }
    ]);
  });

  it("should open greybel.json at the error's line and column on Go to error", async function () {
    window.warningSelection = 'Go to error';
    ProjectFailureReporter.show("Couldn't run", await openProject('{\n  "entries": 1\n}'));
    await settle();

    const [document] = window.openDocuments;

    assert.strictEqual(window.openDocuments.length, 1);
    assert.strictEqual(document!.uri.path, '/project/greybel.json');
    assert.deepStrictEqual(
      [document!.selection!.start.line, document!.selection!.start.character, document!.selection!.end.character],
      [1, 13, 13]
    );
  });

  it('should show a read failure of greybel.json as an error', async function () {
    ProjectFailureReporter.show("Couldn't run", new FileSystemError('permission denied', 'NoPermissions'));

    assert.deepStrictEqual(window.notifications, [
      { severity: 'error', message: "Couldn't run: permission denied", items: [] }
    ]);
  });

  it('should show an error outside greybel.json as an error', async function () {
    const error = await Project.open(URI.file('/project/main.src'), {
      folder: URI.file('/project'),
      profile: 'missing',
      read: async () => undefined
    }).catch((error: unknown) => error);

    assert.ok(error instanceof ProjectError);
    assert.strictEqual(ProjectFailureReporter.showManifestError("Couldn't run", error), false);
    ProjectFailureReporter.show("Couldn't run", error);
    assert.deepStrictEqual(
      window.notifications.map((notification) => notification.severity),
      ['error']
    );
  });
});

describe('DistinctFailureReporter', function () {
  beforeEach(function () {
    window.notifications.length = 0;
    window.warningSelection = undefined;
  });

  it('should report each distinct error of greybel.json once, and again after it is read', async function () {
    const reporter = new DistinctFailureReporter('Watch build skipped');
    const first = await openProject('{ "entries": [');
    const second = await openProject('{ "entries": 1 }');

    reporter.show(first);
    reporter.show(first);
    reporter.show(second);

    assert.deepStrictEqual(
      window.notifications.map((notification) => [notification.severity, notification.message]),
      [
        ['warning', 'Watch build skipped: greybel.json is invalid: line 1, column 15: the input ends before a value'],
        ['warning', `Watch build skipped: greybel.json is invalid: ${(second as { reason: string }).reason}`]
      ]
    );

    reporter.clear('file:///project/greybel.json');
    reporter.show(first);

    assert.strictEqual(window.notifications.length, 3);
  });
});
