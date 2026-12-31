import { EventEmitter } from "node:events";
import { do_not_optimize } from "mitata";
import { OneShotEmitter } from "../../src/index.js";
import type { BenchGroup } from "../case.js";

const WAITERS = 16;

class BenchmarkEmitter extends OneShotEmitter {}

function consumeValue(value: unknown): void {
  do_not_optimize(value);
}

export const oneShot: BenchGroup = {
  name: `registering ${WAITERS} one-shot listeners then notifying`,
  cases: [
    {
      name: "CallbackNext",
      prepare() {
        const next = new BenchmarkEmitter();
        const emitter = next.emitter;
        const waiters = Array.from(
          { length: WAITERS },
          () => (value: unknown) => consumeValue(value),
        );

        return () => {
          for (const waiter of waiters) emitter.add(waiter);
          next.emit(1, undefined);
        };
      },
    },
    {
      name: "node EventEmitter once",
      prepare() {
        const emitter = new EventEmitter();
        emitter.setMaxListeners(0);
        const waiters = Array.from(
          { length: WAITERS },
          () => (value: unknown) => consumeValue(value),
        );

        return () => {
          for (const waiter of waiters) emitter.once("value", waiter);
          emitter.emit("value", 1);
        };
      },
    },
    {
      name: "array swap",
      prepare() {
        let pendingListeners: Array<(value: unknown) => void> = [];
        const waiters = Array.from(
          { length: WAITERS },
          () => (value: unknown) => consumeValue(value),
        );

        return () => {
          for (const waiter of waiters) pendingListeners.push(waiter);
          const readyListeners = pendingListeners;
          pendingListeners = [];
          for (const fn of readyListeners) fn(1);
        };
      },
    },
  ],
};
