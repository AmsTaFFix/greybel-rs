import { ValueKind } from '@typeport/typedef-core';
import { ListFormat, type VsCodeSetting, VsCodeSettingTable } from 'greybel-project';
import { get, has, isEmpty, isPlainObject, set, unset } from 'lodash-es';
import type { JsonObject, JsonValue } from 'type-fest';
import type { WorkspaceConfiguration } from 'vscode';

export class SettingBinding {
  readonly key: string;
  readonly #path: readonly string[];
  readonly #format?: ListFormat;
  readonly #hasTextValues: boolean;

  constructor(setting: VsCodeSetting) {
    this.key = setting.key;
    this.#path = setting.path;
    this.#format = setting.format;
    this.#hasTextValues = setting.type.kind === ValueKind.Record && setting.type.value.kind === ValueKind.String;
  }

  read(manifest: JsonObject): JsonValue | undefined {
    return get(manifest, this.#path) as JsonValue | undefined;
  }

  write(manifest: JsonObject, value: JsonValue): void {
    set(manifest, this.#path, value);
  }

  delete(manifest: JsonObject): boolean {
    if (!has(manifest, this.#path)) return false;
    unset(manifest, this.#path);

    for (let length = this.#path.length - 1; length > 0; length--) {
      const parent = this.#path.slice(0, length);
      const value: unknown = get(manifest, parent);

      if (!isPlainObject(value) || !isEmpty(value)) break;
      unset(manifest, parent);
    }

    return true;
  }

  convertToSetting(value: JsonValue): JsonValue {
    const items = Array.isArray(value) ? value.map(String) : [];

    switch (this.#format) {
      case ListFormat.CommaList:
        return items.join(',');
      case ListFormat.SpaceList:
        return items.join(' ');
      case ListFormat.First:
        return items[0] ?? null;
      default:
        return value;
    }
  }

  convertToManifestValue(value: JsonValue): JsonValue {
    const text = typeof value === 'string' ? value : '';

    switch (this.#format) {
      case ListFormat.CommaList:
        return text
          .split(',')
          .map((item) => item.trim())
          .filter((item) => item !== '');
      case ListFormat.SpaceList:
        return text.split(' ').filter((item) => item !== '');
      case ListFormat.First:
        return text === '' ? [] : [text];
      default:
        return this.#hasTextValues && isPlainObject(value)
          ? Object.fromEntries(
              Object.entries(value).map(([name, item]) => [
                name,
                typeof item === 'string' ? item : JSON.stringify(item)
              ])
            )
          : value;
    }
  }
}

export class BindingTable {
  readonly #bindings: readonly SettingBinding[];

  constructor(table: VsCodeSettingTable) {
    this.#bindings = table.getSettings().map((setting) => new SettingBinding(setting));
  }

  get values(): readonly SettingBinding[] {
    return this.#bindings;
  }

  readJson(configuration: WorkspaceConfiguration): JsonObject {
    const json: JsonObject = {};

    for (const binding of this.#bindings) {
      const value = configuration.get<JsonValue>(binding.key);

      if (value === undefined || value === null) continue;
      binding.write(json, binding.convertToManifestValue(value));
    }

    return json;
  }
}
