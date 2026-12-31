import type { NextHandler } from '@typeport/duplex-channel';

import type { CensorMode, GuiOp } from '../io.generated.js';
import { PageRouter, type PageChannel } from '../io.provider.generated.js';
import { GuiEvent, type ApplyGuiOps } from '../io.provider.generated.js';

/** `censor` is empty when the protocol message omits it. */
export interface GuiBatch {
  readonly ops: readonly GuiOp[];
  readonly censor: readonly CensorMode[];
}

export type GuiView = (batch: GuiBatch) => void;

/** The runtime validates events with `GuiEvent.IsWithinLimits`; the program window applies de-duplication and refusal rules. */
export class PageGui extends PageRouter {
  readonly #channel: PageChannel;
  readonly #view: GuiView;

  constructor(channel: PageChannel, view: GuiView) {
    super();
    this.#channel = channel;
    this.#view = view;
  }

  /** `id` is absent for `Close`. */
  sendEvent(event: GuiEvent.Fields): void {
    this.#channel.send(new GuiEvent(event));
  }

  override handleApplyGuiOps(message: ApplyGuiOps, next: NextHandler<void>): void | Promise<void> {
    this.#view({ ops: message.ops, censor: message.censor ?? [] });

    return next();
  }
}
