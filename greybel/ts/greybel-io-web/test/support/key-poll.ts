export function createKeyEvent(key: string, code: string, options: Partial<KeyboardEvent> = {}): KeyboardEvent {
  return { key, code, repeat: false, ctrlKey: false, altKey: false, metaKey: false, ...options } as KeyboardEvent;
}
