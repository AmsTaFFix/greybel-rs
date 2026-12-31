import { describe, expect, it } from "vitest";
import { Emitter } from "../src/emitter.js";
import * as emitter from "../src/index.js";
import { OneShotEmitter } from "../src/next.js";

describe("emitter", () => {
  it("should expose exactly the public runtime surface", () => {
    const expected = {
      Emitter,
      OneShotEmitter,
    };

    const runtimeExports = { ...emitter };

    expect(runtimeExports).toEqual(expected);
  });
});
