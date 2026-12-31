import { GITHUB_REPOSITORY } from 'greybel-endpoints';

import * as doctor from '../doctor/doctor.client.generated';
import { BepInExMajor, Feature, Readiness, type StatusReport } from '../doctor/greyhack-setup.generated';

export type BepInExChoice =
  | { readonly kind: 'retain' }
  | { readonly kind: 'install'; readonly major: BepInExMajor }
  | { readonly kind: 'zip'; readonly file: string | null }
  | { readonly kind: 'remove' };

export type HookChoice =
  | { readonly kind: 'retain' }
  | { readonly kind: 'release' }
  | { readonly kind: 'file'; readonly file: string | null }
  | { readonly kind: 'remove' };

export interface SetupForm {
  readonly bepinex: BepInExChoice;
  readonly hook: HookChoice;
  readonly port: string;
  readonly terminalExtension: boolean;
  readonly removeSteamApi: boolean;
}

export type GameChange =
  | { readonly kind: 'installBepInEx'; readonly major: BepInExMajor }
  | { readonly kind: 'installBepInExZip'; readonly file: string }
  | { readonly kind: 'removeBepInEx' }
  | { readonly kind: 'installHookRelease'; readonly major: BepInExMajor | null }
  | { readonly kind: 'installHookFile'; readonly major: BepInExMajor | null; readonly file: string }
  | { readonly kind: 'removeHook' }
  | { readonly kind: 'setPort'; readonly port: number }
  | { readonly kind: 'setFeatures'; readonly features: readonly Feature[] }
  | { readonly kind: 'removeSteamApi'; readonly file: string };

export type SetupChange = GameChange | { readonly kind: 'setPortSetting'; readonly port: number };

export type SetupPlanResult =
  | { readonly kind: 'changes'; readonly changes: readonly SetupChange[] }
  | { readonly kind: 'problem'; readonly problem: string };

/** Orders the changes as greyhack-setup's window runs them. */
export class SetupPlan {
  static readonly REPOSITORY = GITHUB_REPOSITORY;

  readonly #report: StatusReport;
  readonly #settingPort: number;

  constructor(report: StatusReport, settingPort: number) {
    this.#report = report;
    this.#settingPort = settingPort;
  }

  static getAssemblyName(major: BepInExMajor): string {
    return major === BepInExMajor.Stable ? 'GreyHackMessageHook5' : 'GreyHackMessageHook';
  }

  static createMessage(change: GameChange): doctor.GameChange {
    switch (change.kind) {
      case 'installBepInEx':
        return new doctor.GameChange.InstallBepInEx({ major: change.major });
      case 'installBepInExZip':
        return new doctor.GameChange.InstallBepInExArchive({ path: change.file });
      case 'removeBepInEx':
        return new doctor.GameChange.RemoveBepInEx();
      case 'installHookRelease':
        return new doctor.GameChange.InstallHook({ bepinex: change.major ?? undefined });
      case 'installHookFile':
        return new doctor.GameChange.InstallHookAssembly({ path: change.file, bepinex: change.major ?? undefined });
      case 'removeHook':
        return new doctor.GameChange.RemoveHook();
      case 'setPort':
        return new doctor.GameChange.SetPort({ port: change.port });
      case 'setFeatures':
        return new doctor.GameChange.SetFeatures({ features: [...change.features] });
      case 'removeSteamApi':
        return new doctor.GameChange.RemoveDuplicateSteamApi();
    }
  }

  get gamePort(): number {
    return this.#report.status.port ?? this.#report.defaultPort;
  }

  createForm(): SetupForm {
    const { status } = this.#report;

    return {
      bepinex: status.bepinex === null ? { kind: 'install', major: BepInExMajor.Stable } : { kind: 'retain' },
      hook: status.readiness instanceof Readiness.Ready ? { kind: 'retain' } : { kind: 'release' },
      port: String(this.#settingPort),
      terminalExtension: status.features.includes(Feature.TerminalExtension),
      removeSteamApi: status.duplicateSteamApi !== null
    };
  }

  createResult(form: SetupForm): SetupPlanResult {
    const changes: SetupChange[] = [];
    const createProblem = (text: string): SetupPlanResult => ({ kind: 'problem', problem: text });

    switch (form.bepinex.kind) {
      case 'retain':
        break;
      case 'install':
        changes.push({ kind: 'installBepInEx', major: form.bepinex.major });
        break;
      case 'zip':
        if (form.bepinex.file === null) return createProblem('Choose a BepInEx zip file.');
        changes.push({ kind: 'installBepInExZip', file: form.bepinex.file });
        break;
      case 'remove':
        changes.push({ kind: 'removeBepInEx' });
        break;
    }

    const major = this.#getHookMajor(form.bepinex);

    switch (form.hook.kind) {
      case 'retain':
        break;
      case 'remove':
        changes.push({ kind: 'removeHook' });
        break;
      default:
        if (!this.#hasResultingBepInEx(form.bepinex)) {
          return createProblem("The message hook needs BepInEx, which won't be installed.");
        }

        if (form.hook.kind === 'release') {
          changes.push({ kind: 'installHookRelease', major });
          break;
        }

        if (form.hook.file === null) return createProblem("Choose the message hook's file.");

        if (major !== null && SetupPlan.#getFileStem(form.hook.file) !== SetupPlan.getAssemblyName(major)) {
          return createProblem(
            `${form.hook.file} is the wrong file. BepInEx ${major} needs ${SetupPlan.getAssemblyName(major)}.dll.`
          );
        }

        changes.push({ kind: 'installHookFile', major, file: form.hook.file });
    }

    const port = SetupPlan.parsePort(form.port);

    if (port === null) return createProblem('Enter a port: a whole number from 1 to 65535.');
    if (port !== this.gamePort) changes.push({ kind: 'setPort', port });

    const { features } = this.#report.status;
    const hasTerminalExtension = features.includes(Feature.TerminalExtension);

    if (form.terminalExtension !== hasTerminalExtension) {
      const nextFeatures = form.terminalExtension
        ? [...features, Feature.TerminalExtension]
        : features.filter((feature) => feature !== Feature.TerminalExtension);

      changes.push({ kind: 'setFeatures', features: nextFeatures });
    }

    const { duplicateSteamApi } = this.#report.status;

    if (form.removeSteamApi && duplicateSteamApi !== null) {
      changes.push({ kind: 'removeSteamApi', file: duplicateSteamApi });
    }

    if (port !== this.#settingPort) changes.push({ kind: 'setPortSetting', port });

    return { kind: 'changes', changes };
  }

  describe(change: SetupChange): string {
    switch (change.kind) {
      case 'installBepInEx': {
        const release = this.#report.bepinexReleases.find((candidate) => candidate.major === change.major);

        return release === undefined
          ? `Download BepInEx ${change.major} and install it`
          : `Download BepInEx ${release.version} from ${release.url} and install it`;
      }

      case 'installBepInExZip':
        return `Install BepInEx from ${change.file}`;
      case 'removeBepInEx':
        return 'Remove BepInEx (plugins and settings are retained)';
      case 'installHookRelease':
        return `Download the message hook of ${this.#report.hookRelease} from github.com/${SetupPlan.REPOSITORY} and install it`;
      case 'installHookFile':
        return `Install the message hook from ${change.file}`;
      case 'removeHook':
        return 'Remove the message hook';
      case 'setPort':
        return `Set the port to ${change.port}`;
      case 'setFeatures':
        return `Set enabled features to ${SetupPlan.describeFeatures(change.features)}`;
      case 'removeSteamApi':
        return `Remove the duplicate libsteam_api.dylib (${change.file})`;
      case 'setPortSetting':
        return `Set greybel.createIngame.port to ${change.port}`;
    }
  }

  static parsePort(text: string): number | null {
    const digits = text.trim();
    const port = Number(digits);

    return /^\d+$/.test(digits) && port >= 1 && port <= 65535 ? port : null;
  }

  static describeFeatures(features: readonly Feature[]): string {
    if (features.length === 0) return 'none';

    return features.map((feature) => Feature.jsonTexts.get(feature)).join(', ');
  }

  static #getFileStem(path: string): string {
    return (path.split(/[\\/]/).pop() ?? '').replace(/\.[^.]*$/, '');
  }

  #getHookMajor(choice: BepInExChoice): BepInExMajor | null {
    switch (choice.kind) {
      case 'install':
        return choice.major;
      case 'retain':
        return this.#report.status.bepinex?.major ?? null;
      default:
        return null;
    }
  }

  #hasResultingBepInEx(choice: BepInExChoice): boolean {
    return choice.kind === 'retain' ? this.#report.status.bepinex !== null : choice.kind !== 'remove';
  }
}
