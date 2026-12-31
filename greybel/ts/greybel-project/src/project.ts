import {
  AssetSettings as BuiltAssetSettings,
  AutoCompile,
  Build,
  MultilineStringStyle as BuiltStyle,
  PackEntry,
  PackSettings,
  SplitSettings,
  TranspileMode,
  TranspileSettings
} from 'greybel-builder';
import {
  AssetSettings as LaunchedAssetSettings,
  Environment,
  Feature as RuntimeFeature,
  Launch,
  MultilineStringStyle as LaunchedStyle,
  PackEntry as RuntimePackEntry,
  PackSettings as RuntimePackSettings,
  RunUser as LaunchedUser,
  TerminalArea
} from 'greybel-runtime';
import { URI, Utils } from 'vscode-uri';

import {
  BuildMode,
  Feature,
  Indentation,
  Manifest,
  MultilineStringStyle,
  RunUser,
  SyntaxFeature,
  type VariableSettings
} from './greybel.generated.js';
import { ManifestError } from './manifest-error.js';
import { ManifestText } from './manifest-text.js';
import { ProfileChain } from './profile-chain.js';
import { VariableFile } from './variables.js';

const BUILT_STYLES: Readonly<Record<MultilineStringStyle, BuiltStyle>> = {
  [MultilineStringStyle.Replace]: BuiltStyle.Replace,
  [MultilineStringStyle.Concatenation]: BuiltStyle.Concatenation,
  [MultilineStringStyle.Join]: BuiltStyle.Join
};
const LAUNCHED_STYLES: Readonly<Record<MultilineStringStyle, LaunchedStyle>> = {
  [MultilineStringStyle.Replace]: LaunchedStyle.Replace,
  [MultilineStringStyle.Concatenation]: LaunchedStyle.Concatenation,
  [MultilineStringStyle.Join]: LaunchedStyle.Join
};
const LAUNCHED_USERS: Readonly<Record<RunUser, LaunchedUser>> = {
  [RunUser.User]: LaunchedUser.User,
  [RunUser.Root]: LaunchedUser.Root
};
const RUNTIME_FEATURES: Readonly<Record<Feature, RuntimeFeature>> = {
  [Feature.TerminalExtension]: RuntimeFeature.TerminalExtension
};

export type FileRead = (uri: URI) => Promise<string | undefined>;

/** line and column are 1-based. */
export class ProjectError extends Error {
  readonly uri: string;
  readonly reason: string;
  readonly line: number;
  readonly column: number;

  constructor(uri: string, error: Error) {
    super(`${uri}: ${error.message}`);
    this.name = 'ProjectError';
    this.uri = uri;
    this.reason = error.message;
    this.line = error instanceof ManifestError ? error.line : 1;
    this.column = error instanceof ManifestError ? error.column : 1;
  }
}

export interface TerminalLineLimits {
  readonly textPerLine: number;
  readonly tagsPerLine?: number;
}

export interface OpenOptions {
  /** Used without `greybel.json`; relative paths and absolute imports resolve from it. */
  readonly folder: URI;
  readonly read: FileRead;
  readonly profile?: string;
  readonly fallback?: Manifest;
}

export interface LaunchOptions {
  readonly debug?: boolean;
  readonly stopOnEntry?: boolean;
  /** `PROFILE_FUNCTIONS` and `PROFILE_LINES` bits of `greybel-runtime`. */
  readonly profileFlags?: number;
  readonly params?: readonly string[];
  /** In UI pixels. */
  readonly terminalSize?: TerminalArea.Fields;
  /** Overrides `run.features`; an empty list runs with a vanilla Grey Hack terminal. */
  readonly features?: readonly RuntimeFeature[];
}

interface AssetBody {
  readonly files: string[];
  readonly exclude: string[];
  readonly ingameFolder: string;
  readonly bundleModule?: string;
}

export interface BuildOptions {
  readonly ingameDirectory?: string;
  readonly deployPort?: number;
  readonly mode?: BuildMode;
}

export class Project {
  static readonly FILE_NAME = 'greybel.json';
  static readonly ASSET_FOLDER_VARIABLE = 'ASSET_FOLDER';

  readonly root: URI | undefined;
  readonly folder: URI;
  readonly manifest: Manifest;
  readonly buildVariables: Readonly<Record<string, string>>;
  readonly runVariables: Readonly<Record<string, string>>;

  private constructor(
    root: URI | undefined,
    folder: URI,
    manifest: Manifest,
    buildVariables: Readonly<Record<string, string>>,
    runVariables: Readonly<Record<string, string>>
  ) {
    this.root = root;
    this.folder = folder;
    this.manifest = manifest;
    this.buildVariables = buildVariables;
    this.runVariables = runVariables;
  }

  /** Nearest first. */
  static listLocations(document: URI): URI[] {
    const locations: URI[] = [];
    let folder = Utils.dirname(document);

    for (;;) {
      locations.push(Utils.joinPath(folder, Project.FILE_NAME));

      const parent = Utils.dirname(folder);

      if (parent.toString() === folder.toString()) return locations;
      folder = parent;
    }
  }

  static async open(document: URI, options: OpenOptions): Promise<Project> {
    const { root, manifest } = await Project.#discover(document, options);
    const location =
      root === undefined ? 'the defaults (no greybel.json)' : Utils.joinPath(root, Project.FILE_NAME).toString();
    let profileManifest = manifest;

    if (options.profile !== undefined) {
      try {
        profileManifest = new ProfileChain(manifest, options.profile).apply();
      } catch (error) {
        throw new ProjectError(location, error as Error);
      }
    }

    const folder = root ?? options.folder;
    const assetFolder = Project.#resolveAssetFolder(profileManifest);
    const assetVariables: Record<string, string> =
      assetFolder === undefined ? {} : { [Project.ASSET_FOLDER_VARIABLE]: `${assetFolder}/` };

    return new Project(
      root,
      folder,
      profileManifest,
      {
        ...assetVariables,
        ...(await Project.#readVariables(folder, profileManifest.build.variables, options.read))
      },
      {
        ...assetVariables,
        ...(await Project.#readVariables(folder, profileManifest.run.variables, options.read))
      }
    );
  }

  static #resolveAssetFolder(manifest: Manifest): string | undefined {
    const { assets, ingameDirectory, pack } = manifest.build;

    if (assets.files.length === 0 && pack.length === 0) return undefined;

    const folder = assets.ingameFolder.replace(/\/+$/, '');

    return folder.startsWith('/') ? folder : `${ingameDirectory.replace(/\/+$/, '')}/${folder}`;
  }

  static async #discover(document: URI, options: OpenOptions): Promise<{ root: URI | undefined; manifest: Manifest }> {
    for (const location of Project.listLocations(document)) {
      const text = await options.read(location);

      if (text === undefined) continue;

      try {
        return { root: Utils.dirname(location), manifest: new ManifestText(text).read() };
      } catch (error) {
        throw new ProjectError(location.toString(), error as Error);
      }
    }

    return { root: undefined, manifest: options.fallback ?? new Manifest({}) };
  }

  static async #readVariables(
    folder: URI,
    variables: VariableSettings,
    read: FileRead
  ): Promise<Record<string, string>> {
    const values = new Map<string, string>();

    for (const file of variables.files) {
      const text = await read(Utils.resolvePath(folder, file));

      if (text === undefined) continue;
      new VariableFile(text).insertInto(values);
    }

    for (const [name, value] of Object.entries(variables.values)) values.set(name, value);

    return Object.fromEntries([...values].sort(([a], [b]) => Number(a > b) - Number(a < b)));
  }

  resolve(path: string): URI {
    return Utils.resolvePath(this.folder, path);
  }

  getEntries(): URI[] {
    return this.manifest.entries.map((entry) => this.resolve(entry));
  }

  getOutputFolder(): URI {
    return this.resolve(this.manifest.build.output);
  }

  getAssetFolder(): string | undefined {
    return Project.#resolveAssetFolder(this.manifest);
  }

  #createAssetBody(): AssetBody | undefined {
    const ingameFolder = this.getAssetFolder();

    if (ingameFolder === undefined) return undefined;

    const { files, exclude, bundle } = this.manifest.build.assets;

    return { files: [...files], exclude: [...exclude], ingameFolder, bundleModule: bundle?.module };
  }

  get disabledSyntax(): string[] | undefined {
    const names = [...this.manifest.syntax]
      .filter(([, active]) => !active)
      .map(([feature]) => SyntaxFeature.jsonTexts.get(feature)!);

    return names.length === 0 ? undefined : names;
  }

  /** undefined splits long lines as the game does. */
  get lineLimits(): TerminalLineLimits | undefined {
    const limits = this.manifest.run.lineLimits;

    if (limits === null) return undefined;

    return { textPerLine: limits.textPerLine, tagsPerLine: limits.tagsPerLine ?? undefined };
  }

  createTranspileSettings(mode = this.manifest.build.mode): TranspileSettings {
    const { build, format, strictMode } = this.manifest;

    return new TranspileSettings({
      mode: this.#mapTranspileMode(mode),
      obfuscation: build.obfuscation,
      strictMode,
      variables: { ...this.buildVariables },
      nameExclusions: [...build.excludedNamespaces],
      syntaxExclusions: this.disabledSyntax,
      multilineStrings: BUILT_STYLES[build.multilineStrings]
    });
  }

  createBuild(entries: readonly URI[], options: BuildOptions = {}): Build {
    const { build, extensions } = this.manifest;
    const allowImport = options.deployPort === undefined ? build.installer.allowImport : build.deploy.allowImport;

    return new Build({
      entries: entries.map((entry) => entry.toString()),
      root: this.folder.toString(),
      extensions: [...extensions],
      transpile: this.createTranspileSettings(options.mode),
      ingameDirectory: options.ingameDirectory ?? build.ingameDirectory,
      outputName: build.outputName ?? undefined,
      autoCompile: build.autoCompile ? new AutoCompile({ allowImport }) : undefined,
      installerLength: build.installer.active ? build.installer.maxChars : undefined,
      deployPort: options.deployPort,
      split: build.split.active ? new SplitSettings({ maxChars: build.split.maxChars }) : undefined,
      assets: this.#mapAssets((body) => new BuiltAssetSettings(body)),
      pack: this.#mapPack<PackSettings, PackEntry>(
        (body) => new PackSettings(body),
        (entry) => new PackEntry(entry)
      )
    });
  }

  #mapPack<S, E>(
    create: (body: { ingameFolder: string; entries: E[] }) => S,
    createEntry: (body: { files: string[]; palette: string; output: string; module: string; level: number }) => E
  ): S | undefined {
    const { pack } = this.manifest.build;
    const ingameFolder = this.getAssetFolder();

    if (pack.length === 0 || ingameFolder === undefined) return undefined;

    return create({
      ingameFolder,
      entries: pack.map((entry) =>
        createEntry({
          files: [...entry.files],
          palette: entry.palette,
          output: entry.output,
          module: entry.module,
          level: entry.level
        })
      )
    });
  }

  createEnvironment(port?: number, seed = this.manifest.run.seed): Environment {
    const { run } = this.manifest;

    return port === undefined
      ? new Environment.Mock({
          seed,
          memoryLimit: run.memoryLimit,
          user: LAUNCHED_USERS[run.user]
        })
      : new Environment.Game({ port });
  }

  createLaunch(entry: URI, environment: Environment, options: LaunchOptions = {}): Launch {
    const { build, extensions, strictMode, run } = this.manifest;

    return new Launch({
      entry: entry.toString(),
      root: this.folder.toString(),
      extensions: [...extensions],
      environment,
      debug: options.debug ?? false,
      stopOnEntry: options.stopOnEntry ?? false,
      profile: options.profileFlags,
      params: [...(options.params ?? run.params)],
      variables: { ...this.runVariables },
      strictMode,
      programName: run.programName,
      disabledSyntax: this.disabledSyntax,
      multilineStrings: LAUNCHED_STYLES[build.multilineStrings],
      terminalSize: options.terminalSize === undefined ? undefined : new TerminalArea(options.terminalSize),
      features: [...(options.features ?? run.features.map((feature) => RUNTIME_FEATURES[feature]))],
      assets: this.#mapAssets((body) => new LaunchedAssetSettings(body)),
      pack: this.#mapPack<RuntimePackSettings, RuntimePackEntry>(
        (body) => new RuntimePackSettings(body),
        (entry) => new RuntimePackEntry(entry)
      ),
      keyReleaseDelay: run.keyReleaseDelay
    });
  }

  #mapAssets<T>(create: (body: AssetBody) => T): T | undefined {
    const body = this.#createAssetBody();

    return body === undefined ? undefined : create(body);
  }

  #mapTranspileMode(mode: BuildMode): TranspileMode {
    const { build, format } = this.manifest;

    switch (mode) {
      case BuildMode.Uglify:
        return new TranspileMode.Uglify({
          disableLiteralsOptimization: build.disableLiteralsOptimization,
          disableNamespacesOptimization: build.disableNamespacesOptimization
        });
      case BuildMode.Beautify:
        return new TranspileMode.Beautify({
          retainParentheses: format.retainParentheses,
          indentationSpaces: format.indentation === Indentation.Whitespace ? format.indentationSpaces : undefined
        });
      default:
        return new TranspileMode.Default();
    }
  }
}
