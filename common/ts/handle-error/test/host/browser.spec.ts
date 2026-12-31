import { afterEach, describe, expect, it, vi } from "vitest";
import { createReporter, reporter } from "../../src/host/browser.js";
import { has, invoke } from "../../src/utils/methods.js";
import { captureTasks, getThrownError } from "../support/capture-tasks.js";

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("browser host", () => {
  describe("reporter", () => {
    it("should carry a registered handler", () => {
      const target = reporter;

      const hasHandler = has(target);

      expect(hasHandler).toBe(true);
    });
  });

  describe("without reportError", () => {
    it("should decline the error", () => {
      const host = createReporter();

      const acceptanceResult = invoke(host, new Error("boom"));

      expect(acceptanceResult).toBe(false);
    });

    it("should unregister its handler once it declined", () => {
      const host = createReporter();

      invoke(host, new Error("boom"));

      expect(has(host)).toBe(false);
    });

    it("should decline when reportError is not a function", () => {
      vi.stubGlobal("reportError", "not a function");
      const host = createReporter();

      const acceptanceResult = invoke(host, new Error("boom"));

      expect(acceptanceResult).toBe(false);
    });

    it("should keep declining after reportError appears", () => {
      const host = createReporter();
      invoke(host, new Error("first"));
      const reportError = vi.fn();
      vi.stubGlobal("reportError", reportError);

      const acceptanceResult = invoke(host, new Error("second"));

      expect(acceptanceResult).toBe(false);
      expect(reportError).not.toHaveBeenCalled();
    });
  });

  describe("with reportError", () => {
    it("should hand the error to reportError and accept it", () => {
      const reportError = vi.fn();
      vi.stubGlobal("reportError", reportError);
      const host = createReporter();
      const failure = new Error("boom");

      const acceptanceResult = invoke(host, failure);

      expect(acceptanceResult).toBe(true);
      expect(reportError).toHaveBeenCalledExactlyOnceWith(failure);
    });

    it("should call reportError with the global object as this", () => {
      let receiver: unknown;
      vi.stubGlobal("reportError", function (this: unknown) {
        receiver = this;
      });
      const host = createReporter();

      invoke(host, new Error("boom"));

      expect(receiver).toBe(globalThis);
    });

    it("should not throw when reportError throws", () => {
      const { scheduleTask } = captureTasks();
      vi.stubGlobal("queueMicrotask", scheduleTask);
      vi.stubGlobal("reportError", () => {
        throw new Error("reporter broke");
      });
      const host = createReporter();

      const invokeReporter = (): boolean => invoke(host, new Error("boom"));

      expect(invokeReporter).not.toThrow();
    });

    it("should rethrow the error from a microtask when reportError throws", () => {
      const { tasks, scheduleTask } = captureTasks();
      vi.stubGlobal("queueMicrotask", scheduleTask);
      vi.stubGlobal("reportError", () => {
        throw new Error("reporter broke");
      });
      const host = createReporter();
      const failure = new Error("boom");

      const acceptanceResult = invoke(host, failure);

      expect(acceptanceResult).toBe(true);
      expect(tasks.map(getThrownError)).toEqual([failure]);
    });
  });
});
