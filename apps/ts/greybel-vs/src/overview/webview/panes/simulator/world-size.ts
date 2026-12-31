export class WorldSize {
  static readonly #UNITS = ['B', 'KB', 'MB', 'GB', 'TB', 'PB', 'EB'] as const;

  readonly #bytes: number;

  constructor(bytes: string) {
    this.#bytes = Number(bytes);
  }

  format(): string {
    if (this.#bytes < 1024) return `${this.#bytes} B`;

    let value = this.#bytes;
    let unit = 0;

    while (value >= 1024 && unit < WorldSize.#UNITS.length - 1) {
      value /= 1024;
      unit++;
    }

    const displayValue = Math.round(value * 10) / 10;

    return `${Number.isInteger(displayValue) ? displayValue.toFixed(0) : displayValue.toFixed(1)} ${WorldSize.#UNITS[unit]}`;
  }
}
