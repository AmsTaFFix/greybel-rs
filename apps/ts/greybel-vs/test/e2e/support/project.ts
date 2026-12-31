import * as vscode from 'vscode';

import { fixture } from './workspace';

export const MANIFEST = 'greybel.json';

export async function readManifest(): Promise<unknown> {
  const text = await vscode.workspace.fs.readFile(fixture(MANIFEST)).then(
    (bytes) => new TextDecoder().decode(bytes),
    () => undefined
  );

  try {
    return text === undefined ? undefined : JSON.parse(text);
  } catch {
    return undefined;
  }
}

export async function writeManifest(manifest: unknown): Promise<void> {
  await writeManifestText(JSON.stringify(manifest));
}

/** Settings synchronization, watched builds and runs can read `greybel.json` during a write. */
export async function writeManifestText(text: string): Promise<void> {
  const draft = fixture(`.${MANIFEST}.draft`);

  await vscode.workspace.fs.writeFile(draft, new TextEncoder().encode(text));
  await vscode.workspace.fs.rename(draft, fixture(MANIFEST), { overwrite: true });
}

export async function removeManifest(): Promise<void> {
  await vscode.workspace.fs.delete(fixture(MANIFEST)).then(undefined, () => undefined);
}

export function readObfuscation(manifest: unknown): unknown {
  return (manifest as { build?: { obfuscation?: unknown } } | undefined)?.build?.obfuscation;
}

export function isSyntaxOff(manifest: unknown, name: string): boolean {
  return (manifest as { syntax?: Record<string, unknown> } | undefined)?.syntax?.[name] === false;
}
