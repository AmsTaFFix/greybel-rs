import { ProfileTable } from 'greybel-runtime';
import { useState } from 'preact/hooks';

import type { JobFunctionProfile } from '../../../../jobs/job';
import { Pane } from '../../../../webview/ui/pane';
import type { PaneProps } from '../../panes';

const COLUMN_CLASSES: Readonly<Record<string, string>> = {
  name: 'profile-name',
  calls: 'profile-count',
  selfMicroseconds: 'profile-time',
  totalMicroseconds: 'profile-time',
  waitMicroseconds: 'profile-time'
};

export function ProfilerPane({ state: { jobs }, channel, toggle, profiler }: PaneProps) {
  const [table, setTable] = useState(() => new ProfileTable<JobFunctionProfile>());
  const profiles = jobs.filter((job) => job.profile !== undefined);
  const job = profiles.find((item) => item.id === profiler.id) ?? profiles[0];
  const functions = job?.profile === undefined ? [] : table.sortFunctions(job.profile.functions);
  const hasWait = functions.some((item) => item.waitMicroseconds > 0);
  const columns = ProfileTable.columns.filter((column) => hasWait || column.id !== 'waitMicroseconds');

  return (
    <Pane title="Profiler" {...toggle}>
      {job?.profile === undefined ? (
        <p class="empty">Profiled runs appear here.</p>
      ) : (
        <div class="profile-content">
          <div class="profile-run">
            <select
              aria-label="Profiled run"
              value={job.id}
              onChange={(event) => profiler.select(Number(event.currentTarget.value))}
            >
              {profiles.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.title}
                </option>
              ))}
            </select>
            <span>{new Date(job.start).toLocaleTimeString()}</span>
          </div>
          <table class="profile-table">
            <colgroup>
              {columns.map((column) => (
                <col key={column.id} class={COLUMN_CLASSES[column.id]} />
              ))}
            </colgroup>
            <thead>
              <tr>
                {columns.map((column) => (
                  <th key={column.id} aria-sort={table.getAriaSort(column.id)}>
                    <button class="profile-sort" onClick={() => setTable(table.selectColumn(column.id))}>
                      {column.label}
                      {table.column === column.id && (table.direction === 'ascending' ? ' ↑' : ' ↓')}
                    </button>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {functions.map((item, index) => (
                <tr key={`${item.name}:${index}`}>
                  <td title={item.name}>
                    {item.location === undefined ? (
                      <span class="profile-native">{item.name}</span>
                    ) : (
                      <button
                        class="profile-function"
                        title={`${item.name}\n${item.location.uri}:${item.location.line}:${item.location.character}`}
                        onClick={() => channel.post({ type: 'openSource', location: item.location! })}
                      >
                        {item.name}
                      </button>
                    )}
                  </td>
                  <td>{item.calls.toLocaleString()}</td>
                  <td>{ProfileTable.formatTime(item.selfMicroseconds)}</td>
                  <td>{ProfileTable.formatTime(item.totalMicroseconds)}</td>
                  {hasWait ? <td>{ProfileTable.formatTime(item.waitMicroseconds)}</td> : null}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Pane>
  );
}
