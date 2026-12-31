import type { Project } from 'greybel-project';
import type { DebugConfiguration, WorkspaceFolder } from 'vscode';
import type { URI } from 'vscode-uri';

export interface LaunchConfiguration extends DebugConfiguration {
  readonly program: string;
  readonly manifestProfile?: string;
}

/** Base configurations come first to list the workspace-selected `greybel.profile` run before fixed `manifestProfile` runs. */
export class LaunchConfigurationGenerator {
  static readonly TYPE = 'greyscript';
  static readonly VERSION = '0.2.0';

  static create(project: Project, folder: WorkspaceFolder): LaunchConfiguration[] {
    const profiles = Object.keys(project.manifest.profiles);

    return project.getEntries().flatMap((entry) => {
      const relativePath = LaunchConfigurationGenerator.#getRelativePath(entry, folder);
      let program = entry.toString();

      if (entry.scheme === 'file')
        program = relativePath === undefined ? entry.fsPath : `\${workspaceFolder}/${relativePath}`;

      const name = `Greybel: ${relativePath ?? program}`;
      const configuration = { type: LaunchConfigurationGenerator.TYPE, request: 'launch', name, program };

      return [
        configuration,
        ...profiles.map((profile) => ({ ...configuration, name: `${name} (${profile})`, manifestProfile: profile }))
      ];
    });
  }

  static selectNew(current: readonly unknown[], candidates: readonly LaunchConfiguration[]): LaunchConfiguration[] {
    const names = new Set(current.map((configuration) => LaunchConfigurationGenerator.#getName(configuration)));

    return candidates.filter((configuration) => !names.has(configuration.name));
  }

  static #getRelativePath(entry: URI, folder: WorkspaceFolder): string | undefined {
    const prefix = `${folder.uri.path.replace(/\/$/, '')}/`;

    if (entry.scheme !== folder.uri.scheme || entry.authority !== folder.uri.authority) return undefined;
    if (!entry.path.startsWith(prefix)) return undefined;

    return entry.path.slice(prefix.length);
  }

  static #getName(configuration: unknown): unknown {
    return typeof configuration === 'object' && configuration !== null && 'name' in configuration
      ? configuration.name
      : undefined;
  }
}
