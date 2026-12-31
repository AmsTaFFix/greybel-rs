import { JsonWriter } from '@typeport/typecast-json';
import type { MemberMetadata } from '@typeport/typedef-core';

import { Area, CheckId, CheckState, type DoctorReport, type Fix } from './doctor.generated';
import type { DoctorCheck } from '../overview/messages';

export class DoctorCheckTable {
  static getFixId(fix: Fix): string {
    const writer = new JsonWriter();

    fix.writeJson(writer);

    return Object.keys(JSON.parse(writer.getText()) as object)[0] ?? '';
  }

  static create(report: DoctorReport): DoctorCheck[] {
    return report.checks.map((check) => ({
      id: CheckId.jsonTexts.get(check.id) ?? '',
      area: Area.jsonTexts.get(check.area) ?? '',
      description: DoctorCheckTable.#findDocs(CheckId.members, check.id),
      areaDescription: DoctorCheckTable.#findDocs(Area.members, check.area),
      state: CheckState.jsonTexts.get(check.state) ?? '',
      title: check.title,
      detail: check.detail,
      fix: check.fix === null ? null : DoctorCheckTable.getFixId(check.fix),
      manual: check.manual
    }));
  }

  static #findDocs(members: readonly MemberMetadata[], value: number): string | null {
    return members.find((member) => member.value === value)?.docs ?? null;
  }
}
