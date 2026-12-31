import { SetupPlan, type BepInExChoice, type HookChoice, type SetupForm } from '../plan';
import { BepInExMajor, type StatusReport } from '../../doctor/greyhack-setup.generated';
import { Note } from '../../webview/ui/note';
import { Option } from '../../webview/ui/option';
import { Pane } from '../../webview/ui/pane';
import { PathLabel } from '../../webview/ui/path-label';
import type { SetupChannel } from '../messages';

interface ChoiceCardInput {
  report: StatusReport;
  form: SetupForm;
  isInactive: boolean;
  onChange: (form: SetupForm) => void;
}

export function BepInExCard({
  report,
  form,
  isInactive,
  onChange,
  platform,
  channel
}: ChoiceCardInput & { platform: string; channel: SetupChannel }) {
  const { status } = report;
  const select = (bepinex: BepInExChoice) => onChange({ ...form, bepinex });
  const zip = form.bepinex.kind === 'zip' ? form.bepinex.file : null;

  return (
    <Pane title="BepInEx">
      {status.bepinex === null ? null : (
        <Option
          group="bepinex"
          label="Retain the installed BepInEx"
          isCurrentChoice={form.bepinex.kind === 'retain'}
          isInactive={isInactive}
          onSelect={() => select({ kind: 'retain' })}
        />
      )}
      {report.bepinexReleases.map((release) => (
        <Option
          key={release.major}
          group="bepinex"
          label={`Install BepInEx ${release.major} (${release.version}, ${release.major === BepInExMajor.Stable ? 'recommended' : 'beta'})`}
          isCurrentChoice={form.bepinex.kind === 'install' && form.bepinex.major === release.major}
          isInactive={isInactive}
          onSelect={() => select({ kind: 'install', major: release.major })}
        />
      ))}
      {form.bepinex.kind === 'install' && form.bepinex.major === BepInExMajor.Beta && platform === 'darwin' ? (
        <Note>On Apple Silicon Macs, Grey Hack then runs under Rosetta: BepInEx 6 for macOS supports Intel only.</Note>
      ) : null}
      <Option
        group="bepinex"
        label="Install from a zip file"
        isCurrentChoice={form.bepinex.kind === 'zip'}
        isInactive={isInactive}
        onSelect={() => select({ kind: 'zip', file: zip })}
      >
        <button
          class="secondary small"
          disabled={isInactive}
          onClick={() => channel.post({ type: 'chooseFile', target: 'bepinexZip' })}
        >
          Choose file...
        </button>
        {zip === null ? null : <PathLabel path={zip} />}
      </Option>
      {status.bepinex === null ? null : (
        <Option
          group="bepinex"
          label="Remove BepInEx"
          isCurrentChoice={form.bepinex.kind === 'remove'}
          isInactive={isInactive}
          onSelect={() => select({ kind: 'remove' })}
        />
      )}
      {status.bepinex === null ? null : (
        <Note>Installing or removing BepInEx doesn't change its plugins and settings.</Note>
      )}
    </Pane>
  );
}

export function HookCard({
  report,
  form,
  isInactive,
  onChange,
  isPortInUse,
  channel
}: ChoiceCardInput & { isPortInUse: boolean; channel: SetupChannel }) {
  const { status } = report;
  const select = (hook: HookChoice) => onChange({ ...form, hook });
  const file = form.hook.kind === 'file' ? form.hook.file : null;

  return (
    <Pane title="Message hook">
      {status.hook === null ? null : (
        <Option
          group="hook"
          label="Retain the installed message hook"
          isCurrentChoice={form.hook.kind === 'retain'}
          isInactive={isInactive}
          onSelect={() => select({ kind: 'retain' })}
        />
      )}
      <Option
        group="hook"
        label={`Download ${report.hookRelease}`}
        isCurrentChoice={form.hook.kind === 'release'}
        isInactive={isInactive}
        onSelect={() => select({ kind: 'release' })}
      />
      <Option
        group="hook"
        label="Install from a file"
        isCurrentChoice={form.hook.kind === 'file'}
        isInactive={isInactive}
        onSelect={() => select({ kind: 'file', file })}
      >
        <button
          class="secondary small"
          disabled={isInactive}
          onClick={() => channel.post({ type: 'chooseFile', target: 'hookAssembly' })}
        >
          Choose file...
        </button>
        {file === null ? null : <PathLabel path={file} />}
      </Option>
      {status.hook === null ? null : (
        <Option
          group="hook"
          label="Remove the message hook"
          isCurrentChoice={form.hook.kind === 'remove'}
          isInactive={isInactive}
          onSelect={() => select({ kind: 'remove' })}
        />
      )}
      <div class="port">
        <label for="port">Port</label>
        <input
          id="port"
          type="text"
          inputMode="numeric"
          value={form.port}
          disabled={isInactive}
          onInput={(event) => onChange({ ...form, port: event.currentTarget.value })}
        />
        <span class="note">The message hook listens on it; applying also sets greybel.createIngame.port.</span>
      </div>
      {isPortInUse ? <p class="warning">Port {form.port.trim()} is already used on this computer.</p> : null}
      <label class="option">
        <input
          type="checkbox"
          checked={form.terminalExtension}
          disabled={isInactive}
          onChange={(event) => onChange({ ...form, terminalExtension: event.currentTarget.checked })}
        />
        Terminal extension
      </label>
      <Note>Greybel terminal commands, scene drawing and key capture in the player's terminal window.</Note>
    </Pane>
  );
}

export function SteamLibraryCard({ report, form, isInactive, onChange }: ChoiceCardInput) {
  const file = report.status.duplicateSteamApi;

  if (file == null) return null;

  return (
    <Pane title="Steam library">
      <label class="option">
        <input
          type="checkbox"
          checked={form.removeSteamApi}
          disabled={isInactive}
          onChange={(event) => onChange({ ...form, removeSteamApi: event.currentTarget.checked })}
        />
        Remove the duplicate libsteam_api.dylib
      </label>
      <Note>{file} crashes Grey Hack under BepInEx, because Steam's library is then found twice.</Note>
    </Pane>
  );
}

export function getPortToCheck(report: StatusReport | null, form: SetupForm | null): number | null {
  if (report === null || form === null) return null;

  const port = SetupPlan.parsePort(form.port);

  return port !== null && port !== (report.status.port ?? report.defaultPort) ? port : null;
}
