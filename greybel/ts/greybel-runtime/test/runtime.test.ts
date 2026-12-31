import { execFileSync } from 'node:child_process';

import { afterEach, beforeAll, describe, expect, inject, it } from 'vitest';

import { GuiEventKind, GuiOp, PageGui, type GuiBatch } from 'greybel-io-web';

import {
  Continue,
  Exit,
  Scopes,
  SetBreakpoints,
  SourceBreakpoint,
  StackTrace,
  Step,
  StepMode,
  StopReason,
  Variables
} from '../src/index.js';
import {
  BUILD_TIMEOUT,
  EXAMPLE,
  IDLE_TIME,
  launch,
  MAIN,
  PROGRAM,
  children,
  start,
  TIMEOUT_MARGIN
} from './support/runtime.js';

beforeAll(() => {
  execFileSync('cargo', ['build', '--quiet', '--package', 'greybel-runtime', '--example', EXAMPLE], {
    cwd: inject('rust'),
    stdio: 'inherit'
  });
}, BUILD_TIMEOUT);

afterEach(() => {
  for (const child of children.splice(0)) child.kill();
});

describe('the Rust runtime over standard input and output', () => {
  it('should run a program and show what it prints', async () => {
    const { editor, screen } = start([[MAIN, PROGRAM]]);

    const exit = await launch(editor, false);

    expect(exit).toBeInstanceOf(Exit.Completion);
    expect(screen.printedTexts).toEqual(['2\n3']);
  });

  it('should stop at a breakpoint, step into a call and show its variables', async () => {
    const { editor, recorder, screen } = start([[MAIN, PROGRAM]]);

    await editor.send(new SetBreakpoints({ uri: MAIN, breakpoints: [new SourceBreakpoint({ line: 6 })] }));

    const exit = launch(editor, true);

    await recorder.awaitStop();
    editor.send(new Step({ mode: StepMode.Into }));
    await recorder.awaitStop();

    const frames = await editor.send(new StackTrace());
    const [locals] = await editor.send(new Scopes({ frame: frames[0].id }));
    const variables = await editor.send(new Variables({ reference: locals.reference }));

    editor.send(new Continue());

    expect(recorder.stops.map((stop) => [stop.reason, stop.location?.line])).toEqual([
      [StopReason.Breakpoint, 6],
      [StopReason.Step, 2]
    ]);
    expect(frames.map((frame) => frame.name)).toEqual(['f', 'main.src']);
    expect(variables.map((variable) => [variable.name, variable.value])).toEqual([['x', '1']]);
    expect(await exit).toBeInstanceOf(Exit.Completion);
    expect(screen.printedTexts).toEqual(['2\n3']);
  });

  it(
    'should stay connected while the program is stopped for longer than the health checks allow silence',
    async () => {
      const { editor, recorder, screen } = start([[MAIN, PROGRAM]]);

      await editor.send(new SetBreakpoints({ uri: MAIN, breakpoints: [new SourceBreakpoint({ line: 6 })] }));

      const exit = launch(editor, true);

      await recorder.awaitStop();
      await new Promise((resolve) => setTimeout(resolve, IDLE_TIME));
      editor.send(new Continue());

      expect(await exit).toBeInstanceOf(Exit.Completion);
      expect(screen.printedTexts).toEqual(['2\n3']);
    },
    IDLE_TIME + TIMEOUT_MARGIN
  );

  it("should show the program's window on the page and take the page's events", async () => {
    const batches: GuiBatch[] = [];
    const program = 'w = create_window("T")\nw.add_button("b")\nw.show\ne = w.wait_event\nprint([e.type, e.id])';
    const { editor, screen } = start([[MAIN, program]], (page) => {
      const gui = new PageGui(page, (batch) => {
        batches.push(batch);
        if (!batch.ops.some((op) => op instanceof GuiOp.ShowWindow)) return;
        gui.sendEvent({ window: 1, id: 'b', kind: GuiEventKind.Click, values: {} });
      });

      return [gui];
    });

    const exit = await launch(editor, false);
    const ops = batches.flatMap((batch) => batch.ops);

    expect(exit).toBeInstanceOf(Exit.Completion);
    expect(screen.printedTexts).toEqual(['["click", "b"]']);
    expect(ops[0]).toBeInstanceOf(GuiOp.CreateWindow);
    expect(ops.at(-1)).toBeInstanceOf(GuiOp.CloseWindow);
    expect(batches.every((batch) => batch.censor.length === 0)).toBe(true);
  });
});
