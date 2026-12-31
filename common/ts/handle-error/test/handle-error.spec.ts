import { afterEach, describe, expect, it, vi } from "vitest";
import { captureTasks, getThrownError } from "./support/capture-tasks.js";
import { createFakeProcess } from "./support/fake-process.js";
import { runWithGlobal } from "./support/globals.js";
import { cleanups, importFreshHandleError, runFixture } from "./support/handle-error.js";

afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
  vi.unstubAllGlobals();
});

describe("handleError", () => {
  describe("with a context handler", () => {
    it("should hand the error to the context handler", async () => {
      const handleError = await importFreshHandleError();
      const context = {};
      const handler = vi.fn(() => true);
      handleError.add(context, handler);
      const failure = new Error("boom");

      handleError(failure, context);

      expect(handler).toHaveBeenCalledExactlyOnceWith(failure);
    });

    it("should not reach the host reporters once the context handler took the error", async () => {
      const reportError = vi.fn();
      vi.stubGlobal("reportError", reportError);
      const handleError = await importFreshHandleError();
      const context = {};
      handleError.add(context, () => true);
      const fake = createFakeProcess();

      runWithGlobal("process", fake.process, () =>
        handleError(new Error("boom"), context),
      );

      expect(reportError).not.toHaveBeenCalled();
      expect(fake.emittedEvents).toEqual([]);
    });

    it("should fall through to the host reporters when the context handler declines", async () => {
      const reportError = vi.fn();
      vi.stubGlobal("reportError", reportError);
      const handleError = await importFreshHandleError();
      const context = {};
      handleError.add(context, () => false);
      const failure = new Error("boom");

      handleError(failure, context);

      expect(reportError).toHaveBeenCalledExactlyOnceWith(failure);
    });

    it("should no longer reach a handler once it was removed", async () => {
      vi.stubGlobal("reportError", vi.fn());
      const handleError = await importFreshHandleError();
      const context = {};
      const handler = vi.fn(() => true);
      handleError.add(context, handler);
      handleError.remove(context);

      handleError(new Error("boom"), context);

      expect(handler).not.toHaveBeenCalled();
    });

    it("should propagate an error thrown by the context handler", async () => {
      const handleError = await importFreshHandleError();
      const context = {};
      const handlerFailure = new Error("handler broke");
      handleError.add(context, () => {
        throw handlerFailure;
      });

      const reportFailure = (): void => handleError(new Error("boom"), context);

      expect(reportFailure).toThrow(handlerFailure);
    });

    it("should ignore a context that cannot carry a handler", async () => {
      const reportError = vi.fn();
      vi.stubGlobal("reportError", reportError);
      const handleError = await importFreshHandleError();
      const failure = new Error("boom");

      handleError(failure, "not a context");

      expect(reportError).toHaveBeenCalledExactlyOnceWith(failure);
    });
  });

  describe("without a context", () => {
    it("should use a handler registered on the global object", async () => {
      const handleError = await importFreshHandleError();
      const handler = vi.fn(() => true);
      handleError.add(globalThis, handler);
      cleanups.push(() => handleError.remove(globalThis));
      const failure = new Error("boom");

      handleError(failure);

      expect(handler).toHaveBeenCalledExactlyOnceWith(failure);
    });
  });

  describe("with reportError", () => {
    it("should hand the error to reportError", async () => {
      const reportError = vi.fn();
      vi.stubGlobal("reportError", reportError);
      const handleError = await importFreshHandleError();
      const failure = new Error("boom");

      handleError(failure);

      expect(reportError).toHaveBeenCalledExactlyOnceWith(failure);
    });

    it("should not emit on the process once reportError took the error", async () => {
      vi.stubGlobal("reportError", vi.fn());
      const handleError = await importFreshHandleError();
      const fake = createFakeProcess();

      runWithGlobal("process", fake.process, () => handleError(new Error("boom")));

      expect(fake.emittedEvents).toEqual([]);
    });

    it("should rethrow the error from a microtask when reportError throws", async () => {
      vi.stubGlobal("reportError", () => {
        throw new Error("reporter broke");
      });
      const { tasks, scheduleTask } = captureTasks();
      vi.stubGlobal("queueMicrotask", scheduleTask);
      const handleError = await importFreshHandleError();
      const failure = new Error("boom");

      handleError(failure);

      expect(tasks.map(getThrownError)).toEqual([failure]);
    });
  });

  describe("without reportError", () => {
    it("should emit the error on the process", async () => {
      const handleError = await importFreshHandleError();
      const fake = createFakeProcess();
      const failure = new Error("boom");

      runWithGlobal("process", fake.process, () => handleError(failure));

      expect(fake.emittedEvents).toEqual([
        ["uncaughtExceptionMonitor", failure, "uncaughtException"],
        ["uncaughtException", failure, "uncaughtException"],
      ]);
    });

    it("should not throw when a process listener throws", async () => {
      const handleError = await importFreshHandleError();
      const fake = createFakeProcess(() => {
        throw new Error("listener broke");
      });
      const { scheduleTask } = captureTasks();
      vi.stubGlobal("queueMicrotask", scheduleTask);

      const reportFailure = (): void =>
        runWithGlobal("process", fake.process, () =>
          handleError(new Error("boom")),
        );

      expect(reportFailure).not.toThrow();
    });
  });

  describe("without reportError and process.emit", () => {
    it("should rethrow the error from a microtask", async () => {
      const { tasks, scheduleTask } = captureTasks();
      vi.stubGlobal("queueMicrotask", scheduleTask);
      const handleError = await importFreshHandleError();
      const failure = new Error("boom");

      runWithGlobal("process", {}, () => handleError(failure));

      expect(tasks.map(getThrownError)).toEqual([failure]);
    });
  });

  describe("in a real Node process", () => {
    it("should deliver each error to the uncaught listeners before the caller continues", () => {
      const fixture = "listening.ts";

      const result = runFixture(fixture);

      expect(result.status).toBe(0);
      expect(JSON.parse(String(result.stdout))).toEqual([
        "monitor:first:uncaughtException",
        "uncaught:first:uncaughtException",
        "after-first",
        "monitor:second:uncaughtException",
        "uncaught:second:uncaughtException",
        "after-second",
      ]);
    });

    it("should let Node print the error and exit with code 1 once the caller finished when nothing listens", () => {
      const fixture = "unlistened.ts";

      const result = runFixture(fixture);

      expect(String(result.stdout)).toBe("after\n");
      expect(String(result.stderr)).toContain("Error: boom");
      expect(result.status).toBe(1);
    });
  });
});
