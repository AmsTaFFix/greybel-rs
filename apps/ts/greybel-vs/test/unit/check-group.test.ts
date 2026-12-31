import * as assert from 'assert';

import type { DoctorCheck } from '../../src/overview/messages';
import { groupChecks } from '../../src/overview/webview/panes/health/check-group';

function createCheck(id: string, area: string): DoctorCheck {
  return {
    id,
    area,
    state: 'ok',
    title: id,
    detail: '',
    description: null,
    areaDescription: null,
    fix: null,
    manual: null
  };
}

describe('groupChecks', function () {
  it('should group the checks by area in the order the areas first appear', function () {
    const groups = groupChecks([
      createCheck('programs', 'programs'),
      createCheck('daemon', 'daemon'),
      createCheck('blocked-programs', 'programs'),
      createCheck('game', 'game')
    ]);

    assert.deepStrictEqual(
      groups.map(({ area, checks }) => [area, checks.map(({ id }) => id)]),
      [
        ['programs', ['programs', 'blocked-programs']],
        ['daemon', ['daemon']],
        ['game', ['game']]
      ]
    );
  });

  it('should return no group without checks', function () {
    assert.deepStrictEqual(groupChecks([]), []);
  });
});
