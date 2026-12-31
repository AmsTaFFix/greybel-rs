import {
  RangeSet,
  StateEffect,
  StateField,
  type EditorState,
  type Extension,
  type StateEffectType
} from '@codemirror/state';
import { Decoration, EditorView, GutterMarker, gutter, type DecorationSet } from '@codemirror/view';

class BreakpointMarker extends GutterMarker {
  override toDOM(): Node {
    const marker = document.createElement('span');

    marker.className = 'cm-breakpoint';

    return marker;
  }
}

const BREAKPOINT = new BreakpointMarker();
const STOP_LINE = Decoration.line({ class: 'cm-stop-line' });
const FRAME_LINE = Decoration.line({ class: 'cm-frame-line' });

/** All lines are one-based. */
export class BreakpointGutter {
  readonly #toggleBreakpoint = StateEffect.define<number>();
  readonly #setStopLine = StateEffect.define<number | undefined>();
  readonly #setFrameLine = StateEffect.define<number | undefined>();
  readonly #field = StateField.define<RangeSet<GutterMarker>>({
    create: () => RangeSet.empty,
    update: (breakpoints, transaction) => {
      let nextBreakpoints = breakpoints.map(transaction.changes);

      for (const effect of transaction.effects) {
        if (!effect.is(this.#toggleBreakpoint)) continue;

        let hasBreakpoint = false;

        nextBreakpoints.between(effect.value, effect.value, () => {
          hasBreakpoint = true;
        });
        nextBreakpoints = hasBreakpoint
          ? nextBreakpoints.update({ filter: (startPosition) => startPosition !== effect.value })
          : nextBreakpoints.update({ add: [BREAKPOINT.range(effect.value)] });
      }

      return nextBreakpoints;
    }
  });

  readonly #stopLineField = this.#defineLineField(this.#setStopLine, STOP_LINE);
  readonly #frameLineField = this.#defineLineField(this.#setFrameLine, FRAME_LINE);

  createExtension(onChange: (lines: number[]) => void): Extension {
    return [
      this.#field,
      this.#stopLineField,
      this.#frameLineField,
      gutter({
        class: 'cm-breakpoint-gutter',
        markers: (view) => view.state.field(this.#field),
        initialSpacer: () => BREAKPOINT,
        domEventHandlers: {
          mousedown: (view, line) => {
            view.dispatch({ effects: this.#toggleBreakpoint.of(line.from) });
            onChange(this.getLines(view.state));

            return true;
          }
        }
      }),
      EditorView.updateListener.of((update) => {
        if (!update.docChanged || update.state.field(this.#field).size === 0) return;
        onChange(this.getLines(update.state));
      })
    ];
  }

  getLines(state: EditorState): number[] {
    const lines: number[] = [];
    const field = state.field(this.#field, false);

    if (field === undefined) return lines;

    const cursor = field.iter();

    for (; cursor.value !== null; cursor.next()) lines.push(state.doc.lineAt(cursor.from).number);

    return lines;
  }

  restore(state: EditorState, lines: readonly number[]): EditorState {
    const effects = lines
      .filter((line) => line >= 1 && line <= state.doc.lines)
      .map((line) => this.#toggleBreakpoint.of(state.doc.line(line).from));

    return effects.length === 0 ? state : state.update({ effects }).state;
  }

  showStopLines(view: EditorView, stopLine: number | undefined, frameLine: number | undefined): void {
    const isDocumentLine = (line: number | undefined): line is number =>
      line !== undefined && line >= 1 && line <= view.state.doc.lines;
    const shownStop = isDocumentLine(stopLine) ? stopLine : undefined;
    const shownFrame = isDocumentLine(frameLine) ? frameLine : undefined;
    const target = shownFrame ?? shownStop;
    const effects = [this.#setStopLine.of(shownStop), this.#setFrameLine.of(shownFrame)];

    view.dispatch({
      effects:
        target === undefined
          ? effects
          : [...effects, EditorView.scrollIntoView(view.state.doc.line(target).from, { y: 'center' })]
    });
  }

  #defineLineField(setLine: StateEffectType<number | undefined>, decoration: Decoration): StateField<DecorationSet> {
    return StateField.define<DecorationSet>({
      create: () => Decoration.none,
      update: (lines, transaction) => {
        let nextDecorations = lines.map(transaction.changes);

        for (const effect of transaction.effects) {
          if (!effect.is(setLine)) continue;
          nextDecorations =
            effect.value === undefined
              ? Decoration.none
              : Decoration.set([decoration.range(transaction.state.doc.line(effect.value).from)]);
        }

        return nextDecorations;
      },
      provide: (field) => EditorView.decorations.from(field)
    });
  }
}
