import { ProviderWorkerDriver } from '@typeport/duplex-provider-driver-worker';
import { openApiReference } from 'greybel-api-reference-web';
import { EditorChannel, EditorRouter, type OpenDocument } from 'greybel-api-reference-web/editor';
import referenceWasm from 'greybel-api-reference-web/greybel-api-reference-web.wasm?url';
import { DOCUMENTATION_SITE } from 'greybel-endpoints';
import { useEffect, useRef } from 'preact/hooks';

import type { ProjectEditor } from '../editor/view.js';
import { useServices } from './services.js';

class ExampleRouter extends EditorRouter {
  constructor(private readonly editor: ProjectEditor) {
    super();
  }

  override handleOpenDocument(message: OpenDocument): void {
    this.editor.insertCode(message.content);
  }
}

export interface ReferencePanelConfiguration {
  readonly editor: ProjectEditor;
}

export function ReferencePanel({ editor }: ReferencePanelConfiguration) {
  const rootRef = useRef<HTMLDivElement>(null);
  const { wasm } = useServices();

  useEffect(() => {
    const root = rootRef.current;

    if (root === null) return;

    const closeReference = wasm.load('API reference', referenceWasm).then((module) => {
      const { port1, port2 } = new MessageChannel();
      const examples = ProviderWorkerDriver.adopt(port1);
      const examplesChannel = new EditorChannel(examples.transport, { routers: [new ExampleRouter(editor)] });

      examples.start();

      const reference = openApiReference(root, {
        wasm: module,
        editor: port2,
        documentationUrl: DOCUMENTATION_SITE
      });

      return () => {
        reference.close();
        examplesChannel.close();
        examples.dispose();
      };
    });

    return () => void closeReference.then((close) => close());
  }, [editor]);

  return <aside class="reference-panel" ref={rootRef} />;
}
