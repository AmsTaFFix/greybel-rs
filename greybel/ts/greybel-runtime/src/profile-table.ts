export type ProfileColumn = 'name' | 'calls' | 'selfMicroseconds' | 'totalMicroseconds' | 'waitMicroseconds';
export type SortDirection = 'ascending' | 'descending';
export type AriaSort = SortDirection | 'none';

export interface ProfileTableRow<Microseconds extends number | bigint> {
  readonly name: string;
  readonly calls: number;
  readonly selfMicroseconds: Microseconds;
  readonly totalMicroseconds: Microseconds;
  readonly waitMicroseconds: Microseconds;
}

export interface ProfileTableColumn {
  readonly id: ProfileColumn;
  readonly label: string;
}

export class ProfileTable<Row extends ProfileTableRow<number> | ProfileTableRow<bigint> = ProfileTableRow<number>> {
  static readonly columns: readonly ProfileTableColumn[] = [
    { id: 'name', label: 'Function' },
    { id: 'calls', label: 'Calls' },
    { id: 'selfMicroseconds', label: 'Self' },
    { id: 'totalMicroseconds', label: 'Total' },
    { id: 'waitMicroseconds', label: 'Wait' }
  ];

  constructor(
    readonly column: ProfileColumn = 'selfMicroseconds',
    readonly direction: SortDirection = 'descending'
  ) {}

  selectColumn(column: ProfileColumn): ProfileTable<Row> {
    if (column !== this.column) return new ProfileTable(column, column === 'name' ? 'ascending' : 'descending');

    return new ProfileTable(column, this.direction === 'ascending' ? 'descending' : 'ascending');
  }

  getAriaSort(column: ProfileColumn): AriaSort {
    return this.column === column ? this.direction : 'none';
  }

  sortFunctions(functions: readonly Row[]): Row[] {
    const factor = this.direction === 'ascending' ? 1 : -1;

    return [...functions].sort((left, right) => this.#compareFunctions(left, right) * factor);
  }

  #compareFunctions(left: Row, right: Row): number {
    if (this.column === 'name') return left.name.localeCompare(right.name);

    return ProfileTable.#compareValues(left[this.column], right[this.column]);
  }

  static #compareValues(left: number | bigint, right: number | bigint): number {
    if (left < right) return -1;
    if (left > right) return 1;

    return 0;
  }

  static formatTime(microseconds: number | bigint): string {
    if (microseconds < 1000) return `${Math.round(Number(microseconds))} µs`;
    if (microseconds < 1_000_000) return `${(Number(microseconds) / 1000).toFixed(1)} ms`;

    return `${(Number(microseconds) / 1_000_000).toFixed(2)} s`;
  }
}
