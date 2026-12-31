import type { BenchGroup } from "./case.js";
import { oneShot } from "./cases/next.js";
import { registrationCycle, notifyOne, notifySixteen } from "./cases/notifier.js";

export const groups: readonly BenchGroup[] = [
  notifyOne,
  notifySixteen,
  registrationCycle,
  oneShot,
];
