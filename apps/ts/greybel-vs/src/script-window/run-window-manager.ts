import { ApplyGuiOps, GuiEventKind, GuiOp, type GuiBatch, type GuiEvent } from 'greybel-io-web';

import type { ScriptWindowPanel } from './panel';

export interface ScriptWindowOpener {
  open(window: GuiOp.CreateWindow): ScriptWindowPanel;
}

export interface RunWindowFactory {
  createRun(send: (event: GuiEvent.Fields) => void): RunWindowManager;
}

class WindowEntry {
  readonly createOp: GuiOp.CreateWindow;
  readonly batchQueue: ApplyGuiOps[] = [];
  panel: ScriptWindowPanel | undefined;
  isShown = false;
  isClosed = false;

  constructor(createOp: GuiOp.CreateWindow) {
    this.createOp = createOp;
  }

  get window(): number {
    return this.createOp.window;
  }
}

/** Matches `Terminal.ApplyGuiOps`: routes ops to the latest `CreateWindow` and opens its panel on the first `ShowWindow`. */
export class RunWindowManager {
  readonly #opener: ScriptWindowOpener;
  readonly #send: (event: GuiEvent.Fields) => void;
  readonly #entries = new Set<WindowEntry>();
  /** `Terminal.scriptWindow`. */
  #current: WindowEntry | undefined;
  #isOver = false;

  constructor(opener: ScriptWindowOpener, send: (event: GuiEvent.Fields) => void) {
    this.#opener = opener;
    this.#send = send;
  }

  apply(batch: GuiBatch): void {
    if (this.#isOver) return;

    const flushes = new Map<WindowEntry, GuiOp[]>();

    for (const op of batch.ops) {
      if (op instanceof GuiOp.CreateWindow) {
        this.#current = new WindowEntry(op);
        this.#entries.add(this.#current);
      } else if (this.#current === undefined || (op as GuiOp & { window: number }).window !== this.#current.window) {
        continue;
      }

      const entry = this.#current;

      flushes.set(entry, [...(flushes.get(entry) ?? []), op]);
      if (op instanceof GuiOp.ShowWindow) entry.isShown = true;
      if (!(op instanceof GuiOp.CloseWindow)) continue;

      entry.isClosed = true;
      this.#current = undefined;
    }

    for (const [entry, ops] of flushes) {
      const message = new ApplyGuiOps({ ops, censor: [...batch.censor] });

      if (entry.isClosed) {
        this.#remove(entry);
      } else if (entry.panel !== undefined) {
        entry.panel.apply(message);
      } else {
        entry.batchQueue.push(message);
        if (entry.isShown) this.#open(entry);
      }
    }
  }

  /** Closes the run's panels without sending events. */
  end(): void {
    this.#isOver = true;
    this.#current = undefined;
    for (const entry of this.#entries) entry.panel?.dispose();
    this.#entries.clear();
  }

  #open(entry: WindowEntry): void {
    const panel = this.#opener.open(entry.createOp);

    entry.panel = panel;
    panel.listen({
      onEvent: (event) => {
        this.#send(event);
        if (event.kind !== GuiEventKind.Close || event.window !== entry.window) return;

        // The window's title-bar close removed it on the page.
        this.#close(entry);
      },
      onTabClose: (values) => {
        entry.panel = undefined;
        this.#send({ window: entry.window, kind: GuiEventKind.Close, values });
        this.#close(entry);
      }
    });

    for (const message of entry.batchQueue.splice(0)) panel.apply(message);
  }

  /** `ScriptWindow.CloseTaskBar` closes the window without a `CloseWindow` op. */
  #close(entry: WindowEntry): void {
    entry.isClosed = true;
    if (this.#current === entry) this.#current = undefined;
    this.#remove(entry);
  }

  #remove(entry: WindowEntry): void {
    entry.panel?.dispose();
    entry.panel = undefined;
    this.#entries.delete(entry);
  }
}
