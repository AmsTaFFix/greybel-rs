import { type FunctionProfile, ProfileTable, type ProfileReport, type SourceLocation } from 'greybel-runtime';
import { useMemo, useState } from 'preact/hooks';

export interface ProfileReportViewConfiguration {
  readonly report: ProfileReport;
  readonly onOpen: (location: SourceLocation) => void;
}

export function ProfileReportView({ report, onOpen }: ProfileReportViewConfiguration) {
  const [table, setTable] = useState(() => new ProfileTable<FunctionProfile>());
  const functions = useMemo(() => table.sortFunctions(report.functions), [table, report]);

  return (
    <div class="profile-report">
      <table aria-label="Profile report">
        <caption>
          Total includes called functions. Wait is time in wait, user_input, poll_input and other waits.
        </caption>
        <thead>
          <tr>
            {ProfileTable.columns.map((column) => (
              <th key={column.id} aria-sort={table.getAriaSort(column.id)}>
                <button type="button" onClick={() => setTable((current) => current.selectColumn(column.id))}>
                  {column.label}
                </button>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {functions.map((functionProfile) => {
            const { location } = functionProfile;
            const open = () => {
              if (location === undefined) return;
              onOpen(location);
            };

            return (
              <tr
                key={`${functionProfile.name}:${location?.uri ?? ''}:${location?.line ?? ''}`}
                class={location === undefined ? 'native-function' : 'script-function'}
                data-function={functionProfile.name}
                tabIndex={location === undefined ? undefined : 0}
                onClick={open}
                onKeyDown={(event) => {
                  if (location === undefined || (event.key !== 'Enter' && event.key !== ' ')) return;
                  event.preventDefault();
                  open();
                }}
              >
                <th scope="row">
                  {functionProfile.name}
                  {location === undefined && <span class="native-marker">native</span>}
                </th>
                <td>{functionProfile.calls}</td>
                <td>{ProfileTable.formatTime(functionProfile.selfMicroseconds)}</td>
                <td>{ProfileTable.formatTime(functionProfile.totalMicroseconds)}</td>
                <td>{ProfileTable.formatTime(functionProfile.waitMicroseconds)}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
