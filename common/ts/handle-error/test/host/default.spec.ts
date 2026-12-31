import { afterEach, describe, expect, it, vi } from "vitest";
import { createReporter, reporter } from "../../src/host/default.js";
import { has, invoke } from "../../src/utils/methods.js";
import { captureTasks, getThrownError } from "../support/capture-tasks.js";
import { runWithGlobal } from "../support/globals.js";

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("default host", () => {
  describe("reporter", () => {
    it("should carry a registered handler", () => {
      const target = reporter;

      const hasHandler = has(target);

      expect(hasHandler).toBe(true);
    });
  });

  describe("createReporter", () => {
    it("should build a new reporter on every call", () => {
      const first = createReporter();

      const second = createReporter();

      expect(second).not.toBe(first);
      expect(has(second)).toBe(true);
    });
  });

  describe("with queueMicrotask", () => {
    it("should accept the error", () => {
      const { scheduleTask } = captureTasks();
      vi.stubGlobal("queueMicrotask", scheduleTask);
      const host = createReporter();

      const acceptanceResult = invoke(host, new Error("boom"));

      expect(acceptanceResult).toBe(true);
    });

    it("should rethrow the error from a microtask", () => {
      const { tasks, scheduleTask } = captureTasks();
      vi.stubGlobal("queueMicrotask", scheduleTask);
      const host = createReporter();
      const failure = new Error("boom");

      invoke(host, failure);

      expect(tasks.map(getThrownError)).toEqual([failure]);
    });

    it("should not throw before the microtask runs", () => {
      const { scheduleTask } = captureTasks();
      vi.stubGlobal("queueMicrotask", scheduleTask);
      const host = createReporter();

      const invokeReporter = (): boolean => invoke(host, new Error("boom"));

      expect(invokeReporter).not.toThrow();
    });

    it("should rethrow the same non-error value", () => {
      const { tasks, scheduleTask } = captureTasks();
      vi.stubGlobal("queueMicrotask", scheduleTask);
      const host = createReporter();
      const failure = "plain string";

      invoke(host, failure);

      expect(getThrownError(tasks[0])).toBe(failure);
    });
  });

  describe("without queueMicrotask", () => {
    it("should rethrow the error from process.nextTick", () => {
      vi.stubGlobal("queueMicrotask", undefined);
      const { tasks, scheduleTask } = captureTasks();
      const host = createReporter();
      const failure = new Error("boom");

      const acceptanceResult = runWithGlobal("process", { nextTick: scheduleTask }, () =>
        invoke(host, failure),
      );

      expect(acceptanceResult).toBe(true);
      expect(tasks.map(getThrownError)).toEqual([failure]);
    });

    it("should keep the mechanism it chose on its first report", () => {
      vi.stubGlobal("queueMicrotask", undefined);
      const nextTick = captureTasks();
      const microtasks = captureTasks();
      const host = createReporter();
      runWithGlobal("process", { nextTick: nextTick.scheduleTask }, () =>
        invoke(host, new Error("first")),
      );
      vi.stubGlobal("queueMicrotask", microtasks.scheduleTask);
      const failure = new Error("second");

      runWithGlobal("process", { nextTick: nextTick.scheduleTask }, () =>
        invoke(host, failure),
      );

      expect(microtasks.tasks).toEqual([]);
      expect(getThrownError(nextTick.tasks[1])).toBe(failure);
    });
  });

  describe("without queueMicrotask and process.nextTick", () => {
    it("should rethrow the error from a timer", () => {
      vi.stubGlobal("queueMicrotask", undefined);
      const { tasks, scheduleTask } = captureTasks();
      vi.stubGlobal("setTimeout", scheduleTask);
      const host = createReporter();
      const failure = new Error("boom");

      const acceptanceResult = runWithGlobal("process", undefined, () =>
        invoke(host, failure),
      );

      expect(acceptanceResult).toBe(true);
      expect(tasks.map(getThrownError)).toEqual([failure]);
    });
  });
});
