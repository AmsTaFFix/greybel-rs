import { useEffect, useRef } from 'preact/hooks';

import type { SetupPlan, SetupPlanResult } from '../plan';

export interface LogLine {
  readonly text: string;
  readonly isFailure: boolean;
}

export function ActionBar({
  result,
  log,
  isInProgress,
  onReview
}: {
  result: SetupPlanResult | null;
  log: readonly LogLine[];
  isInProgress: boolean;
  onReview: () => void;
}) {
  const logElement = useRef<HTMLDivElement>(null);
  const canApply = !isInProgress && result?.kind === 'changes' && result.changes.length > 0;

  useEffect(() => {
    logElement.current?.scrollTo({ top: logElement.current.scrollHeight });
  }, [log]);

  return (
    <footer class="setup-footer">
      {log.length === 0 ? null : (
        <div class="log" ref={logElement} role="log">
          {log.map((line, index) => (
            <div key={index} class={line.isFailure ? 'failure' : undefined}>
              {line.text}
            </div>
          ))}
        </div>
      )}
      <div class="bar">
        <span class={!isInProgress && result?.kind === 'problem' ? 'summary failure' : 'summary'} role="status">
          {isInProgress ? 'Applying the changes...' : describeResult(result)}
        </span>
        <button class="apply" disabled={!canApply} onClick={onReview}>
          Apply...
        </button>
      </div>
    </footer>
  );
}

function describeResult(result: SetupPlanResult | null): string {
  if (result === null) return '';
  if (result.kind === 'problem') return result.problem;

  switch (result.changes.length) {
    case 0:
      return 'Nothing to change.';
    case 1:
      return '1 change to apply.';
    default:
      return `${result.changes.length} changes to apply.`;
  }
}

export function ReviewDialog({
  plan,
  result,
  onApply,
  onCancel
}: {
  plan: SetupPlan;
  result: Extract<SetupPlanResult, { kind: 'changes' }>;
  onApply: () => void;
  onCancel: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);

  useEffect(() => dialog.current?.showModal(), []);

  return (
    <dialog ref={dialog} aria-label="Apply these changes?" onCancel={onCancel}>
      <h2>Apply these changes?</h2>
      <ul>
        {result.changes.map((change, index) => (
          <li key={index}>{plan.describe(change)}</li>
        ))}
      </ul>
      <div class="dialog-buttons">
        <button class="secondary" onClick={onCancel}>
          Cancel
        </button>
        <button onClick={onApply}>Apply</button>
      </div>
    </dialog>
  );
}
