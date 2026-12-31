import * as vscode from 'vscode';

import { fixture, waitFor } from './workspace';

export const FOLDER = 'new-project';

type Window = typeof vscode.window;

/** A late file event can make VS Code reload an open greybel.json after a plain write truncates it. */
export async function write(path: string, text: string): Promise<void> {
  const draft = fixture(`${FOLDER}/.${path}.draft`);

  await vscode.workspace.fs.writeFile(draft, new TextEncoder().encode(text));
  await vscode.workspace.fs.rename(draft, fixture(`${FOLDER}/${path}`), { overwrite: true });
}

export async function read(path: string): Promise<string> {
  return new TextDecoder().decode(await vscode.workspace.fs.readFile(fixture(`${FOLDER}/${path}`)));
}

export async function stubReplacePrompt(response: string | undefined, run: () => Thenable<unknown>): Promise<string[]> {
  const window = vscode.window as { -readonly [K in keyof Window]: Window[K] };
  const original = window.showWarningMessage;
  const prompts: string[] = [];

  window.showWarningMessage = (async (message: string) => {
    prompts.push(message);

    return response;
  }) as Window['showWarningMessage'];

  try {
    await run();
  } finally {
    window.showWarningMessage = original;
  }

  return prompts;
}

export async function waitForDiagnostics(uri: vscode.Uri): Promise<readonly vscode.Diagnostic[]> {
  await waitFor(`diagnostics of ${uri.path}`, () => vscode.languages.getDiagnostics(uri).length > 0);

  return vscode.languages.getDiagnostics(uri);
}
