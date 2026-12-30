import { Tag, ValueKind, type FieldMetadata, type StructMetadata, type ValueType } from '@typeport/typedef-core';

import { ListFormat, Manifest } from './greybel.generated.js';

const SETTING_TAG = 'vscode_setting';
const SECTION_TAG = 'vscode_section';
const FORMAT_TAG = 'vscode_format';

export interface VsCodeSetting {
  readonly key: string;
  /** The JSON key path below the root struct. */
  readonly path: readonly string[];
  /** Absent when the value is written as the JSON does. */
  readonly format?: ListFormat;
  readonly type: ValueType;
}

export class VsCodeSettingTable {
  static readonly SECTION = 'greybel';

  readonly #settings: readonly VsCodeSetting[];

  constructor(root: StructMetadata = Manifest) {
    this.#settings = this.#collect(root, [], undefined);
  }

  getSettings(): readonly VsCodeSetting[] {
    return this.#settings;
  }

  #collect(type: StructMetadata, path: readonly string[], section: string | undefined): VsCodeSetting[] {
    return type.fields.flatMap((field): VsCodeSetting[] => {
      const fieldPath = [...path, field.property];
      const setting = this.#findText(field, SETTING_TAG);

      if (setting !== undefined) {
        const key = section === undefined ? setting : `${section}.${setting}`;
        const format = Tag.find(field.tags, FORMAT_TAG)?.value as ListFormat | undefined;

        return [{ key: this.#removeSection(key), path: fieldPath, format, type: field.type }];
      }

      const inner = this.#findStruct(field.type);

      return inner === undefined ? [] : this.#collect(inner, fieldPath, this.#findText(field, SECTION_TAG) ?? section);
    });
  }

  #removeSection(key: string): string {
    const prefix = `${VsCodeSettingTable.SECTION}.`;

    return key.startsWith(prefix) ? key.slice(prefix.length) : key;
  }

  #findText(field: FieldMetadata, tag: string): string | undefined {
    const value = Tag.find(field.tags, tag)?.value;

    return typeof value === 'string' ? value : undefined;
  }

  #findStruct(type: ValueType): StructMetadata | undefined {
    if (type.kind === ValueKind.Nullable) return this.#findStruct(type.value);

    return type.kind === ValueKind.Struct ? type.resolve() : undefined;
  }
}
