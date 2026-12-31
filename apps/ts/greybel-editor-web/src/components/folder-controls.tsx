import { useEffect, useRef, useState } from 'preact/hooks';

import type { ProjectEditor } from '../editor/view.js';
import { Archive } from '../files/archive.js';
import { LocalFolder } from '../files/local-folder.js';
import type { ProjectFileManager } from '../project-file-manager.js';
import type { ProjectContent } from '../project/content.js';
import { useServices } from './services.js';

const STORE_DELAY = 500;

export interface FolderControlsConfiguration {
  readonly files: ProjectFileManager;
  readonly editor: ProjectEditor | undefined;
  readonly folder: LocalFolder | undefined;
  readonly onOpen: (content: ProjectContent, folder: LocalFolder | undefined) => void;
  readonly onNotice: (message: string) => void;
}

function describeError(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function listPaths(paths: readonly string[]): string {
  return paths.length <= 5 ? paths.join(', ') : `${paths.slice(0, 5).join(', ')} and ${paths.length - 5} more`;
}

export function FolderControls({ files, editor, folder, onOpen, onNotice }: FolderControlsConfiguration) {
  const { paths, folders } = useServices();
  const input = useRef<HTMLInputElement>(null);
  const [hasRequest, setRequest] = useState(false);

  useEffect(() => {
    if (folder === undefined) return;

    let timer: ReturnType<typeof setTimeout> | undefined;
    const unsubscribe = files.subscribe(() => {
      clearTimeout(timer);
      timer = setTimeout(() => void folder.store(files.content), STORE_DELAY);
    });

    return () => {
      clearTimeout(timer);
      unsubscribe();
    };
  }, [folder, files]);

  useEffect(() => {
    if (folder === undefined || editor === undefined) return;

    const reportedConflicts = new Set<string>();
    const reload = async () => {
      if (!(await folder.hasPermission())) return;

      const changes = await folder.findChanges(files);

      for (const [path, code] of changes.updates) {
        if (files.has(path)) editor.replace(path, code);
        else files.create(path, code);
      }

      const conflicts = changes.conflicts.filter((path) => !reportedConflicts.has(path));

      for (const path of conflicts) reportedConflicts.add(path);
      if (conflicts.length > 0) {
        onNotice(`${listPaths(conflicts)} changed on disk and in the editor. Save to disk overwrites them.`);
      }

      if (changes.deletions.length > 0) {
        onNotice(`${listPaths(changes.deletions)} were deleted on disk. Save to disk writes them again.`);
      }

      if (changes.updates.size === 0) return;

      await folder.store(files.content);
    };

    const onFocus = () => void reload().catch((error: unknown) => onNotice(describeError(error)));

    window.addEventListener('focus', onFocus);

    return () => window.removeEventListener('focus', onFocus);
  }, [folder, editor, files]);

  const openFolder = async () => {
    if (!LocalFolder.isAvailable) {
      input.current?.click();

      return;
    }

    setRequest(true);
    try {
      const selection = await LocalFolder.pick(folders, paths);

      if (selection === undefined) return;
      onOpen(await selection.read(), selection);
    } catch (error) {
      onNotice(describeError(error));
    } finally {
      setRequest(false);
    }
  };

  const openFiles = async (files: FileList | null) => {
    if (files === null || files.length === 0) return;

    try {
      onOpen(await LocalFolder.readFiles(files, paths), undefined);
      onNotice('This browser opens folders read-only. Download the project to save it.');
    } catch (error) {
      onNotice(describeError(error));
    }
  };

  const save = async () => {
    if (folder === undefined) return;

    setRequest(true);
    try {
      if (!(await folder.requestPermission())) {
        onNotice(`Greybel Editor may not write ${folder.name}.`);

        return;
      }

      const plan = await folder.planSave(files);

      if (plan.writes.length === 0 && plan.deletions.length === 0) {
        onNotice(`${folder.name} is up to date.`);

        return;
      }

      const warnings = [
        plan.conflicts.length > 0 ? `${listPaths(plan.conflicts)} changed on disk since it was read.` : '',
        plan.deletions.length > 0 ? `${listPaths(plan.deletions)} will be deleted from ${folder.name}.` : ''
      ].filter((warning) => warning !== '');

      if (warnings.length > 0 && !confirm(`${warnings.join('\n')}\n\nSave to disk?`)) return;
      await folder.save(files, plan);
      onNotice(`Saved ${plan.writes.length} file(s) to ${folder.name}.`);
    } catch (error) {
      onNotice(describeError(error));
    } finally {
      setRequest(false);
    }
  };

  const download = () => {
    const archive = new Archive();

    for (const [path, code] of files.content.files) archive.add(path, code);
    archive.download(`${folder?.name ?? 'project'}.zip`);
  };

  return (
    <>
      <button
        type="button"
        class="open-folder"
        disabled={hasRequest}
        title="Open folder"
        aria-label="Open folder"
        onClick={() => void openFolder()}
      >
        <span class="codicon codicon-folder-opened" aria-hidden="true" />
      </button>
      {folder !== undefined && (
        <button
          type="button"
          class="save-to-disk"
          disabled={hasRequest}
          title="Save to disk"
          aria-label="Save to disk"
          onClick={() => void save()}
        >
          <span class="codicon codicon-save" aria-hidden="true" />
        </button>
      )}
      <button type="button" class="download-project" title="Download" aria-label="Download" onClick={download}>
        <span class="codicon codicon-desktop-download" aria-hidden="true" />
      </button>
      <input
        ref={input}
        type="file"
        class="folder-input"
        hidden
        // @ts-expect-error webkitdirectory isn't in Preact's attribute types.
        webkitdirectory=""
        multiple
        onChange={(event) => void openFiles(event.currentTarget.files)}
      />
    </>
  );
}
