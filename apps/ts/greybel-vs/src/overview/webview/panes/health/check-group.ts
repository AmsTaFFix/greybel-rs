import type { DoctorCheck } from '../../../messages';

export interface CheckGroup {
  readonly area: string;
  readonly description: string | null;
  readonly checks: readonly DoctorCheck[];
}

export function groupChecks(checks: readonly DoctorCheck[]): CheckGroup[] {
  const groups = new Map<string, DoctorCheck[]>();

  for (const check of checks) {
    const group = groups.get(check.area);

    if (group === undefined) groups.set(check.area, [check]);
    else group.push(check);
  }

  return [...groups].map(([area, items]) => ({ area, description: items[0]?.areaDescription ?? null, checks: items }));
}
