import type { OverviewState } from '../messages';

export type PaneId = 'project' | 'jobs' | 'profiler' | 'game' | 'simulator' | 'health';

export interface ViewState {
  readonly collapseChoices: readonly PaneId[];
  readonly expandChoices: readonly PaneId[];
  readonly healthProblems: readonly string[];
}

export interface PaneToggle {
  readonly hasCollapsedBody: boolean;
  readonly onToggle: () => void;
}

export class PaneLayout {
  static readonly ORDER: readonly PaneId[] = ['project', 'jobs', 'profiler', 'game', 'simulator', 'health'];

  readonly #collapseChoices: ReadonlySet<PaneId>;
  readonly #expandChoices: ReadonlySet<PaneId>;
  readonly #healthProblems: readonly string[];

  constructor(
    collapseChoices: Iterable<PaneId> = [],
    expandChoices: Iterable<PaneId> = [],
    healthProblems: readonly string[] = []
  ) {
    this.#collapseChoices = new Set(collapseChoices);
    this.#expandChoices = new Set(expandChoices);
    this.#healthProblems = healthProblems;
  }

  static read(state: unknown): PaneLayout {
    const value = (typeof state === 'object' && state !== null ? state : {}) as Partial<
      Record<keyof ViewState, unknown>
    >;

    return new PaneLayout(
      PaneLayout.#readPanes(value.collapseChoices),
      PaneLayout.#readPanes(value.expandChoices),
      Array.isArray(value.healthProblems) ? value.healthProblems.filter((id) => typeof id === 'string') : []
    );
  }

  static listHealthProblems(state: OverviewState): string[] {
    const problems = (state.doctor?.checks ?? []).filter((check) => check.state === 'problem').map(({ id }) => id);

    return state.doctor === null && state.canInstallNativePrograms ? ['programs', ...problems] : problems;
  }

  static listPanes(state: OverviewState): PaneId[] {
    const hasProfile = state.jobs.some((job) => job.profile !== undefined);

    return PaneLayout.ORDER.filter((pane) => pane !== 'profiler' || hasProfile);
  }

  isCollapsed(pane: PaneId): boolean {
    if (this.#collapseChoices.has(pane)) return true;
    if (this.#expandChoices.has(pane)) return false;
    if (pane === 'health') return this.#healthProblems.length === 0;

    return pane === 'simulator';
  }

  toggle(pane: PaneId): PaneLayout {
    return this.#choose(pane, !this.isCollapsed(pane));
  }

  expand(pane: PaneId): PaneLayout {
    return this.#choose(pane, false);
  }

  updateHealthProblems(problems: readonly string[]): PaneLayout {
    const isSame =
      problems.length === this.#healthProblems.length && problems.every((id) => this.#healthProblems.includes(id));

    if (isSame) return this;

    const hasNewProblem = problems.some((id) => !this.#healthProblems.includes(id));
    const collapseChoices = [...this.#collapseChoices].filter((pane) => !hasNewProblem || pane !== 'health');

    return new PaneLayout(collapseChoices, this.#expandChoices, [...problems]);
  }

  createViewState(): ViewState {
    return {
      collapseChoices: [...this.#collapseChoices],
      expandChoices: [...this.#expandChoices],
      healthProblems: this.#healthProblems
    };
  }

  #choose(pane: PaneId, isCollapsed: boolean): PaneLayout {
    const collapseChoices = new Set(this.#collapseChoices);
    const expandChoices = new Set(this.#expandChoices);

    collapseChoices.delete(pane);
    expandChoices.delete(pane);
    (isCollapsed ? collapseChoices : expandChoices).add(pane);

    return new PaneLayout(collapseChoices, expandChoices, this.#healthProblems);
  }

  static #readPanes(value: unknown): PaneId[] {
    return Array.isArray(value) ? value.filter((pane): pane is PaneId => PaneLayout.ORDER.includes(pane)) : [];
  }
}
