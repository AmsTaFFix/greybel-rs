import { afterEach, describe, expect, it, vi } from "vitest";
import { createReporter, reporter } from "../../src/host/node.js";
import { has, invoke } from "../../src/utils/methods.js";
import { captureTasks, getThrownError } from "../support/capture-tasks.js";
import { createFakeProcess } from "../support/fake-process.js";
import { runWithGlobal } from "../support/globals.js";

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("node host", () => {
  describe("reporter", () => {
    it("should carry a registered handler", () => {
      const target = reporter;

      const hasHandler = has(target);

      expect(hasHandler).toBe(true);
    });
  });

  describe("with process.emit", () => {
    it("should emit uncaughtExceptionMonitor and then uncaughtException with the error and its origin", () => {
      const fake = createFakeProcess();
      const host = createReporter();
      const failure = new Error("boom");

      const acceptanceResult = runWithGlobal("process", fake.process, () =>
        invoke(host, failure),
      );

      expect(acceptanceResult).toBe(true);
      expect(fake.emittedEvents).toEqual([
        ["uncaughtExceptionMonitor", failure, "uncaughtException"],
        ["uncaughtException", failure, "uncaughtException"],
      ]);
    });

    it("should dispatch to the listeners before the caller continues", () => {
      const order: Array<string | symbol> = [];
      const fake = createFakeProcess((event) => order.push(event));
      const host = createReporter();

      runWithGlobal("process", fake.process, () => {
        invoke(host, new Error("boom"));
        order.push("caller");
      });

      expect(order).toEqual([
        "uncaughtExceptionMonitor",
        "uncaughtException",
        "caller",
      ]);
    });

    it("should not schedule a rethrow when the listeners took the error", () => {
      const fake = createFakeProcess();
      const { tasks, scheduleTask } = captureTasks();
      vi.stubGlobal("queueMicrotask", scheduleTask);
      const host = createReporter();

      runWithGlobal("process", fake.process, () =>
        invoke(host, new Error("boom")),
      );

      expect(tasks).toEqual([]);
    });

    it("should not throw when an uncaughtException listener throws", () => {
      const fake = createFakeProcess((event) => {
        if (event === "uncaughtException") throw new Error("listener broke");
      });
      const { scheduleTask } = captureTasks();
      vi.stubGlobal("queueMicrotask", scheduleTask);
      const host = createReporter();

      const invokeReporter = (): boolean =>
        runWithGlobal("process", fake.process, () =>
          invoke(host, new Error("boom")),
        );

      expect(invokeReporter).not.toThrow();
    });

    it("should rethrow the error from a microtask when a listener throws", () => {
      const fake = createFakeProcess((event) => {
        if (event === "uncaughtException") throw new Error("listener broke");
      });
      const { tasks, scheduleTask } = captureTasks();
      vi.stubGlobal("queueMicrotask", scheduleTask);
      const host = createReporter();
      const failure = new Error("boom");

      runWithGlobal("process", fake.process, () => invoke(host, failure));

      expect(tasks.map(getThrownError)).toEqual([failure]);
    });

    it("should still emit uncaughtException when a monitor listener throws", () => {
      const fake = createFakeProcess((event) => {
        if (event === "uncaughtExceptionMonitor") {
          throw new Error("monitor broke");
        }
      });
      const { scheduleTask } = captureTasks();
      vi.stubGlobal("queueMicrotask", scheduleTask);
      const host = createReporter();

      runWithGlobal("process", fake.process, () =>
        invoke(host, new Error("boom")),
      );

      expect(fake.emittedEvents.map(([event]) => event)).toEqual([
        "uncaughtExceptionMonitor",
        "uncaughtException",
      ]);
    });
  });

  describe("without a process", () => {
    it("should decline the error", () => {
      const host = createReporter();

      const acceptanceResult = runWithGlobal("process", undefined, () =>
        invoke(host, new Error("boom")),
      );

      expect(acceptanceResult).toBe(false);
    });

    it("should unregister its handler once it declined", () => {
      const host = createReporter();

      runWithGlobal("process", undefined, () => invoke(host, new Error("boom")));

      expect(has(host)).toBe(false);
    });
  });

  describe("with a process shim that has no emit", () => {
    it("should decline the error", () => {
      const host = createReporter();

      const acceptanceResult = runWithGlobal("process", {}, () =>
        invoke(host, new Error("boom")),
      );

      expect(acceptanceResult).toBe(false);
    });

    it("should keep declining after process.emit appears", () => {
      const host = createReporter();
      runWithGlobal("process", {}, () => invoke(host, new Error("first")));
      const fake = createFakeProcess();

      const acceptanceResult = runWithGlobal("process", fake.process, () =>
        invoke(host, new Error("second")),
      );

      expect(acceptanceResult).toBe(false);
      expect(fake.emittedEvents).toEqual([]);
    });
  });
});
