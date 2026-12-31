export type EmittedEvent = [event: string | symbol, error: unknown, origin: unknown];

export interface FakeProcess {
  readonly process: {
    emit(event: string | symbol, error: unknown, origin: unknown): boolean;
  };
  readonly emittedEvents: EmittedEvent[];
}


export function createFakeProcess(
  handleEmit?: (event: string | symbol) => void,
): FakeProcess {
  const emittedEvents: EmittedEvent[] = [];
  return {
    emittedEvents,
    process: {
      emit(event, error, origin) {
        emittedEvents.push([event, error, origin]);
        handleEmit?.(event);
        return true;
      },
    },
  };
}
