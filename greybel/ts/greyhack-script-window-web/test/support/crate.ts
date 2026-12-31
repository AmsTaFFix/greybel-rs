export default function init(): Promise<never> {
  return Promise.reject(new Error('the unit tests have no WebAssembly'));
}

export class ScriptWindowView {
  static font_file(): undefined {
    return undefined;
  }
}
