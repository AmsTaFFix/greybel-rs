import { useEffect, useMemo, useState } from 'preact/hooks';

import type { PanelEvent, SetupChannel, SetupState } from '../messages';
import { SetupPlan, type SetupForm } from '../plan';
import { StatusReportText } from '../report-text';
import { ActionBar, ReviewDialog, type LogLine } from './action-bar';
import { BepInExCard, HookCard, SteamLibraryCard, getPortToCheck } from './choice-cards';
import { GameCard } from './game-card';

interface PortUsage {
  readonly port: number;
  readonly isInUse: boolean;
}

export function SetupPage({ channel }: { channel: SetupChannel }) {
  const [state, setState] = useState<SetupState | null>(null);
  const [form, setForm] = useState<SetupForm | null>(null);
  const [log, setLog] = useState<readonly LogLine[]>([]);
  const [isInProgress, setIsInProgress] = useState(false);
  const [isReviewOpen, setIsReviewOpen] = useState(false);
  const [portUsage, setPortUsage] = useState<PortUsage | null>(null);
  const reportText = state?.reportText ?? null;
  const report = useMemo(() => (reportText === null ? null : StatusReportText.read(reportText)), [reportText]);
  const plan = useMemo(
    () => (report === null || state === null ? null : new SetupPlan(report, state.settingPort)),
    [report, state?.settingPort]
  );
  const result = plan === null || form === null ? null : plan.createResult(form);
  const portToCheck = getPortToCheck(report, form);

  useEffect(
    () =>
      channel.listen((event: PanelEvent) => {
        switch (event.type) {
          case 'state': {
            const { reportText: nextReportText, settingPort, hasFormReset } = event.state;

            setState(event.state);
            if (nextReportText === null) setForm(null);
            else if (hasFormReset)
              setForm(new SetupPlan(StatusReportText.read(nextReportText), settingPort).createForm());
            break;
          }

          case 'file':
            setForm((currentForm) => {
              if (currentForm === null) return currentForm;

              return event.target === 'bepinexZip'
                ? { ...currentForm, bepinex: { kind: 'zip', file: event.path } }
                : { ...currentForm, hook: { kind: 'file', file: event.path } };
            });
            break;
          case 'portUsage':
            setPortUsage({ port: event.port, isInUse: event.isInUse });
            break;
          case 'progress':
            setLog((lines) => [...lines, { text: event.message, isFailure: false }]);
            break;
          case 'completion':
            setLog((lines) => [...lines, { text: `Setup complete. ${event.message}`, isFailure: false }]);
            setIsInProgress(false);
            break;
          case 'failure':
            setLog((lines) => [...lines, { text: `Failure: ${event.message}`, isFailure: true }]);
            setIsInProgress(false);
            break;
        }
      }),
    [channel]
  );

  useEffect(() => channel.post({ type: 'ready' }), [channel]);

  useEffect(() => {
    if (portToCheck === null) return;
    channel.post({ type: 'checkPort', port: portToCheck });
  }, [channel, portToCheck]);

  const apply = () => {
    if (form === null) return;

    setIsReviewOpen(false);
    setIsInProgress(true);
    setLog([]);
    channel.post({ type: 'apply', form });
  };

  return (
    <div class="page">
      <header class="page-header">
        <h1>Grey Hack Setup</h1>
      </header>
      <p class="note intro">Installs the message hook, the BepInEx plugin that connects Greybel to Grey Hack.</p>
      <main>
        {state === null ? (
          <p class="note">Searching for Grey Hack...</p>
        ) : (
          <GameCard state={state} report={report} channel={channel} />
        )}
        {state === null || report === null || form === null ? null : (
          <>
            <BepInExCard
              report={report}
              form={form}
              isInactive={isInProgress}
              onChange={setForm}
              platform={state.platform}
              channel={channel}
            />
            <HookCard
              report={report}
              form={form}
              isInactive={isInProgress}
              onChange={setForm}
              isPortInUse={portToCheck !== null && portUsage?.port === portToCheck && portUsage.isInUse}
              channel={channel}
            />
            <SteamLibraryCard report={report} form={form} isInactive={isInProgress} onChange={setForm} />
          </>
        )}
      </main>
      <ActionBar
        result={report === null ? { kind: 'problem', problem: "Choose the game's folder first." } : result}
        log={log}
        isInProgress={isInProgress}
        onReview={() => setIsReviewOpen(true)}
      />
      {isReviewOpen && plan !== null && result?.kind === 'changes' ? (
        <ReviewDialog plan={plan} result={result} onApply={apply} onCancel={() => setIsReviewOpen(false)} />
      ) : null}
    </div>
  );
}
