import * as assert from 'assert';

import { DoctorCheckTable } from '../../src/doctor/check-table';
import { Area, Check, CheckId, CheckState, DoctorReport } from '../../src/doctor/doctor.generated';
import { createCheckTooltip } from '../../src/overview/webview/panes/health/check-tooltip';

function createReport(manual: string | null): DoctorReport {
  return new DoctorReport({
    checks: [
      new Check({
        id: CheckId.BepInEx,
        area: Area.Game,
        state: CheckState.Problem,
        title: 'BepInEx',
        detail: "BepInEx isn't installed.",
        manual
      })
    ]
  });
}

describe('the tooltips of the Health pane', function () {
  it("should explain each check and area by the schema's documentation", function () {
    const membersWithoutDocs = [
      ...CheckId.members.filter((member) => member.docs === undefined).map(({ name }) => `CheckId.${name}`),
      ...Area.members.filter((member) => member.docs === undefined).map(({ name }) => `Area.${name}`)
    ];

    assert.deepStrictEqual(membersWithoutDocs, []);
  });

  it("should take a check's explanation from the documentation of its id and area", function () {
    const [check] = DoctorCheckTable.create(createReport(null));

    assert.strictEqual(check?.description, CheckId.members.find(({ name }) => name === 'BepInEx')?.docs);
    assert.strictEqual(check?.areaDescription, Area.members.find(({ name }) => name === 'Game')?.docs);
  });

  it("should show the explanation first, then the check's detail and step", function () {
    const [check] = DoctorCheckTable.create(createReport('Run the setup.'));

    assert.strictEqual(
      createCheckTooltip(check!),
      "BepInEx, the mod loader the message hook needs, is installed in the game.\n\nBepInEx isn't installed.\nRun the setup."
    );
  });
});
