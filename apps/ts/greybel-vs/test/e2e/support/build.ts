import * as vscode from 'vscode';

import { TIMEOUT, waitFor } from './workspace';

export const ENTRY = 'project/entry.src';

export const OUTPUT = 'build';

/** macOS recursive-watcher batches can arrive over 89 s late. */
export const FILE_EVENT_WAIT_MS = 150_000;

export const FILE_EVENT_TIMEOUT_MS = TIMEOUT + FILE_EVENT_WAIT_MS;

export const PACK_IMAGE = Uint8Array.from(
  atob('iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAADUlEQVR4nGP4zwAE/wEHAAH/4iOeWQAAAABJRU5ErkJggg=='),
  (character) => character.charCodeAt(0)
);

export async function editorWith(content: string): Promise<vscode.TextEditor> {
  const document = await vscode.workspace.openTextDocument({ language: 'greyscript', content });

  return vscode.window.showTextDocument(document);
}

/** Late file events from earlier tests can make watched builds read a partial manifest. */
export async function writeWithEvent(uri: vscode.Uri, content: Uint8Array): Promise<void> {
  const watcher = vscode.workspace.createFileSystemWatcher(
    new vscode.RelativePattern(vscode.workspace.workspaceFolders![0]!, vscode.workspace.asRelativePath(uri, false))
  );
  const draft = vscode.Uri.joinPath(uri, '..', `.${uri.path.slice(uri.path.lastIndexOf('/') + 1)}.draft`);
  let hasEvent = false;

  watcher.onDidCreate(() => (hasEvent = true));
  watcher.onDidChange(() => (hasEvent = true));

  try {
    await vscode.workspace.fs.writeFile(draft, content);
    await vscode.workspace.fs.rename(draft, uri, { overwrite: true });
    await waitFor(
      `the event for ${vscode.workspace.asRelativePath(uri)}`,
      () => hasEvent,
      undefined,
      FILE_EVENT_WAIT_MS
    );
  } finally {
    watcher.dispose();
  }
}

export async function waitForFiles(folder: vscode.Uri, count: number): Promise<string[]> {
  const read = () =>
    vscode.workspace.fs.readDirectory(folder).then(
      (children) => children.map(([name]) => name),
      () => [] as string[]
    );
  let entries: string[] = [];

  await waitFor(
    `${count} files in ${vscode.workspace.asRelativePath(folder)}`,
    async () => (entries = await read()).length >= count,
    () => `it contains ${entries.length === 0 ? 'nothing' : entries.join(', ')}`
  );

  return entries;
}
