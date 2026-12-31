import { createContext } from 'preact';
import { useContext } from 'preact/hooks';

import type { ManifestLanguageSupport } from '../editor/manifest-language-support.js';
import type { FolderStore } from '../files/folder-store.js';
import type { TooltipHighlighter } from '../editor/tooltip/highlighter.js';
import type { Layout } from '../layout.js';
import type { PathResolver } from '../project/paths.js';
import type { ProjectStorage } from '../project/storage.js';
import type { WatchList } from '../runtime/watch-list.js';
import type { PageDaemon } from '../daemon.js';
import type { WasmLoader } from '../wasm.js';

export interface ServiceContainer {
  readonly paths: PathResolver;
  readonly storage: ProjectStorage;
  readonly folders: FolderStore;
  readonly wasm: WasmLoader;
  readonly daemon: PageDaemon;
  readonly layout: Layout;
  readonly highlighter: TooltipHighlighter;
  readonly manifestLanguageSupport: ManifestLanguageSupport;
  readonly watches: WatchList;
}

export const ServiceContext = createContext<ServiceContainer | undefined>(undefined);

export function useServices(): ServiceContainer {
  const services = useContext(ServiceContext);

  if (services === undefined) throw new Error('A component needs ServiceContext.');

  return services;
}
