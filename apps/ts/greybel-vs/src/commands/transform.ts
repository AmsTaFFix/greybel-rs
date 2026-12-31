import { Transform } from 'greybel-builder';
import { BuildMode } from 'greybel-project';
import vscode, { Range, TextEditor } from 'vscode';

import { BuildFailureReporter } from '../builder/error-message';
import type { BuilderTaskRunner } from '../builder/task-runner';
import { Feature } from '../feature';
import type { ProjectReader } from '../project/reader';

enum TransformOutput {
  Editor,
  Clipboard
}

export class TransformCommand extends Feature {
  readonly #projects: ProjectReader;
  readonly #tasks: BuilderTaskRunner;
  readonly #failureReporter = new BuildFailureReporter();

  constructor(tasks: BuilderTaskRunner, projects: ProjectReader) {
    super();
    this.#projects = projects;
    this.#tasks = tasks;

    this.register(
      vscode.commands.registerTextEditorCommand('greybel.transform.clipboard', (editor) =>
        this.#transform(editor, undefined, TransformOutput.Clipboard)
      ),
      vscode.commands.registerTextEditorCommand('greybel.transform.write', (editor) =>
        this.#transform(editor, undefined, TransformOutput.Editor)
      ),
      vscode.commands.registerTextEditorCommand('greybel.uglify.write', (editor) =>
        this.#transform(editor, BuildMode.Uglify, TransformOutput.Editor)
      ),
      vscode.commands.registerTextEditorCommand('greybel.beautify.write', (editor) =>
        this.#transform(editor, BuildMode.Beautify, TransformOutput.Editor)
      )
    );
  }

  async #transform(editor: TextEditor, mode: BuildMode | undefined, output: TransformOutput): Promise<void> {
    let code: string;

    try {
      const project = await this.#projects.read(editor.document.uri);

      code = await this.#tasks.transform(
        new Transform({
          code: editor.document.getText(),
          transpile: project.createTranspileSettings(mode)
        })
      );
    } catch (error) {
      this.#failureReporter.show("Couldn't transform", error);

      return;
    }

    if (output === TransformOutput.Clipboard) {
      await vscode.env.clipboard.writeText(code);
      vscode.window.showInformationMessage('Transformed code copied to the clipboard.');

      return;
    }

    const document = editor.document;
    const entireRange = new Range(document.lineAt(0).range.start, document.lineAt(document.lineCount - 1).range.end);

    await editor.edit((edit) => edit.replace(entireRange, code));
    vscode.window.showInformationMessage('Transform complete.');
  }
}
