import { describe, expect, it } from 'vitest';

import { ProfileTable, type ProfileTableRow } from '../src/index.js';

describe('ProfileTable', () => {
  const numberRows: ProfileTableRow<number>[] = [
    { name: 'zeta', calls: 2, selfMicroseconds: 20, totalMicroseconds: 80, waitMicroseconds: 5 },
    { name: 'alpha', calls: 1, selfMicroseconds: 10, totalMicroseconds: 100, waitMicroseconds: 15 }
  ];
  const bigintRows: ProfileTableRow<bigint>[] = [
    { name: 'zeta', calls: 2, selfMicroseconds: 20n, totalMicroseconds: 80n, waitMicroseconds: 5n },
    { name: 'alpha', calls: 1, selfMicroseconds: 10n, totalMicroseconds: 100n, waitMicroseconds: 15n }
  ];

  it('should select name ascending and numeric columns descending before toggling', () => {
    const initial = new ProfileTable();
    const byName = initial.selectColumn('name');
    const byCalls = initial.selectColumn('calls');

    expect(initial.column).toBe('selfMicroseconds');
    expect(initial.direction).toBe('descending');
    expect([byName.column, byName.direction]).toEqual(['name', 'ascending']);
    expect(byName.selectColumn('name').direction).toBe('descending');
    expect([byCalls.column, byCalls.direction]).toEqual(['calls', 'descending']);
    expect(byCalls.selectColumn('calls').direction).toBe('ascending');
  });

  it('should sort number and bigint rows with the same rules', () => {
    expect(new ProfileTable('name', 'ascending').sortFunctions(numberRows).map((row) => row.name)).toEqual([
      'alpha',
      'zeta'
    ]);
    expect(new ProfileTable('calls').sortFunctions(numberRows).map((row) => row.calls)).toEqual([2, 1]);
    expect(
      new ProfileTable<ProfileTableRow<bigint>>('totalMicroseconds').sortFunctions(bigintRows).map((row) => row.name)
    ).toEqual(['alpha', 'zeta']);
    expect(
      new ProfileTable<ProfileTableRow<bigint>>('waitMicroseconds', 'ascending')
        .sortFunctions(bigintRows)
        .map((row) => row.name)
    ).toEqual(['zeta', 'alpha']);
  });

  it('should expose column labels and aria sort values', () => {
    const table = new ProfileTable();

    expect(ProfileTable.columns.map((column) => column.id)).toEqual([
      'name',
      'calls',
      'selfMicroseconds',
      'totalMicroseconds',
      'waitMicroseconds'
    ]);
    expect(table.getAriaSort('selfMicroseconds')).toBe('descending');
    expect(table.getAriaSort('name')).toBe('none');
  });

  it('should format microseconds with the microsecond millisecond and second ladder', () => {
    expect(ProfileTable.formatTime(999.4)).toBe('999 µs');
    expect(ProfileTable.formatTime(999n)).toBe('999 µs');
    expect(ProfileTable.formatTime(1000)).toBe('1.0 ms');
    expect(ProfileTable.formatTime(1250n)).toBe('1.3 ms');
    expect(ProfileTable.formatTime(1_000_000)).toBe('1.00 s');
    expect(ProfileTable.formatTime(1_250_000n)).toBe('1.25 s');
  });
});
