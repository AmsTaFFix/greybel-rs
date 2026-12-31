import type { DoctorCheck } from '../../../messages';

export function createCheckTooltip({ description, detail, manual }: DoctorCheck): string {
  return [description, [detail, manual].filter((text) => text !== null).join('\n')]
    .filter((text) => text !== null)
    .join('\n\n');
}
