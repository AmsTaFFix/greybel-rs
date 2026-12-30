import type { Completion, CompletionContext, CompletionResult } from '@codemirror/autocomplete';
import { json } from '@codemirror/lang-json';
import { ensureSyntaxTree, syntaxTree } from '@codemirror/language';
import { setDiagnostics, type Diagnostic } from '@codemirror/lint';
import type { EditorState, Extension, TransactionSpec } from '@codemirror/state';
import { hoverTooltip, type Tooltip } from '@codemirror/view';
import type { SyntaxNode, Tree } from '@lezer/common';
import { get } from 'lodash-es';
import type { JsonValue } from 'type-fest';
import { JsonEnumerationCodec } from '@typeport/typecast-json';
import {
  type EnumerationMetadata,
  type FieldMetadata,
  type MemberMetadata,
  type StructMetadata,
  ValueKind,
  type ValueType
} from '@typeport/typedef-core';

import type { ManifestProblem } from '../project/manifest-problem.js';

const PARSE_TIMEOUT = 200;

interface Setting {
  readonly type: ValueType;
  readonly field?: FieldMetadata;
}

/** `*` in `path` stands for a list item. */
interface JsonLocation {
  readonly path: readonly string[];
  readonly kind: 'name' | 'value';
  readonly node: SyntaxNode | undefined;
  readonly names: readonly string[];
}

export class ManifestLanguageSupport {
  readonly #root: StructMetadata;
  readonly #defaults: JsonValue;

  constructor(root: StructMetadata, defaults: JsonValue) {
    this.#root = root;
    this.#defaults = defaults;
  }

  createExtension(): Extension {
    return [
      json(),
      json().language.data.of({ autocomplete: (context: CompletionContext) => this.#complete(context) }),
      hoverTooltip((view, pos) => this.#createHover(view.state, pos))
    ];
  }

  createProblemUpdate(state: EditorState, problem: ManifestProblem | undefined): TransactionSpec {
    const diagnostics: Diagnostic[] = [];

    if (problem !== undefined) {
      const line = state.doc.line(Math.min(Math.max(problem.line, 1), state.doc.lines));
      const indentation = /^\s*/.exec(line.text)?.[0].length ?? 0;

      diagnostics.push({ from: line.from + indentation, to: line.to, severity: 'error', message: problem.message });
    }

    return setDiagnostics(state, diagnostics);
  }

  #complete(context: CompletionContext): CompletionResult | null {
    const location = this.#findLocation(context.state, context.pos);

    if (location === undefined) return null;

    const setting = this.#findSetting(location.path);

    if (setting === undefined) return null;

    const isStringNode = location.node?.name === 'String' || location.node?.name === 'PropertyName';
    const startPosition = isStringNode ? location.node!.from : context.pos;
    const endPosition = isStringNode ? location.node!.to : context.pos;

    if (!isStringNode && !context.explicit && location.kind === 'name') {
      const previousCharacter = context.state.sliceDoc(Math.max(0, context.pos - 1), context.pos);

      if (!/[{,\s]/.test(previousCharacter)) return null;
    }

    const options =
      location.kind === 'name'
        ? this.#getNameCompletions(setting.type, location, isStringNode)
        : this.#getValueCompletions(setting.type);

    return options.length === 0 ? null : { from: startPosition, to: endPosition, options, filter: true };
  }

  #getNameCompletions(type: ValueType, location: JsonLocation, isStringNode: boolean): Completion[] {
    const apply = (name: string) => (isStringNode ? JSON.stringify(name) : `${JSON.stringify(name)}: `);

    if (type.kind === ValueKind.Record) {
      return this.#getMemberTexts(this.#findEnumeration(type.key))
        .filter(([text]) => !location.names.includes(text))
        .map(([text, member]) => ({ label: text, type: 'property', info: member.docs, apply: apply(text) }));
    }

    return this.#getFields(type)
      .filter((field) => !location.names.includes(field.property))
      .map((field) => ({
        label: field.property,
        type: 'property',
        detail: this.#describeType(field.type),
        info: this.#getDescription(field),
        apply: apply(field.property)
      }));
  }

  #getValueCompletions(type: ValueType): Completion[] {
    const completions: Completion[] = this.#getMemberTexts(this.#findEnumeration(type)).map(([text, member]) => ({
      label: JSON.stringify(text),
      type: 'enum',
      info: member.docs
    }));

    if (this.#unwrapNullable(type).kind === ValueKind.Bool) {
      completions.push({ label: 'true', type: 'keyword', info: undefined });
      completions.push({ label: 'false', type: 'keyword', info: undefined });
    }

    return completions;
  }

  #createHover(state: EditorState, pos: number): Tooltip | null {
    const node = this.#parseTree(state, pos).resolveInner(pos, 1);
    const target = node.name === 'PropertyName' || node.name === 'String' ? node : undefined;

    if (target === undefined) return null;

    const location = this.#findLocation(state, target.from + 1);

    if (location === undefined) return null;

    const text = JSON.parse(state.sliceDoc(target.from, target.to)) as string;
    const lines =
      location.kind === 'name' ? this.#describeName(location.path, text) : this.#describeValue(location.path, text);

    if (lines === undefined) return null;

    return {
      pos: target.from,
      end: target.to,
      above: true,
      create: () => {
        const dom = document.createElement('div');

        dom.className = 'cm-manifest-hover';
        for (const [index, line] of lines.entries()) {
          const element = document.createElement(index === 0 ? 'code' : 'p');

          element.textContent = line;
          dom.append(element);
        }

        return { dom };
      }
    };
  }

  #describeName(path: readonly string[], name: string): string[] | undefined {
    const setting = this.#findSetting([...path, name]);

    if (setting === undefined) return undefined;

    const parent = this.#findSetting(path)?.type;
    const lines = [`${name}: ${this.#describeType(setting.type)}`];
    const description =
      setting.field === undefined
        ? this.#findMember(parent?.kind === ValueKind.Record ? parent.key : undefined, name)?.docs
        : this.#getDescription(setting.field);

    const fallback = this.#findDefault([...path, name]);

    if (description !== undefined) lines.push(description);
    if (fallback !== undefined) lines.push(`Default: ${JSON.stringify(fallback)}`);

    return lines;
  }

  #describeValue(path: readonly string[], text: string): string[] | undefined {
    const member = this.#findMember(this.#findSetting(path)?.type, text);

    if (member?.docs === undefined) return undefined;

    return [JSON.stringify(text), member.docs.replaceAll('\n', ' ')];
  }

  /** Parses explicitly because CodeMirror's time-sliced tree can end before `pos` on busy machines. */
  #parseTree(state: EditorState, pos: number): Tree {
    return ensureSyntaxTree(state, pos, PARSE_TIMEOUT) ?? syntaxTree(state);
  }

  #findLocation(state: EditorState, pos: number): JsonLocation | undefined {
    const innerNode = this.#parseTree(state, pos).resolveInner(pos, -1);

    if ((innerNode.name === '}' || innerNode.name === ']') && pos >= innerNode.to) return undefined;

    const path: string[] = [];
    let kind: JsonLocation['kind'] | undefined;
    let object: SyntaxNode | undefined;

    for (let child: SyntaxNode | null = innerNode; child !== null; child = child.parent) {
      const parent = child.parent;

      if (kind === undefined && child.name === 'Property') {
        const colon = child.getChild(':');

        if (colon !== null && pos >= colon.to) {
          kind = 'value';
          path.unshift(this.#getPropertyName(state, child));
        }
      } else if (kind === undefined) {
        if (child.name === 'PropertyName' || child.name === 'Object') kind = 'name';
        else if (child.name === 'Array' || (parent?.name === 'Property' && child.name !== 'PropertyName')) {
          kind = 'value';
        }
      }

      if (kind === 'name' && object === undefined && child.name === 'Object') object = child;
      if (parent?.name === 'Property' && child.name !== 'PropertyName') {
        path.unshift(this.#getPropertyName(state, parent));
      } else if (parent?.name === 'Array') {
        path.unshift('*');
      }
    }

    if (kind === undefined || (kind === 'name' && object === undefined)) return undefined;

    const ownName = innerNode.name === 'PropertyName' ? this.#getText(state, innerNode) : undefined;
    const names = (object?.getChildren('Property') ?? [])
      .map((property) => this.#getPropertyName(state, property))
      .filter((name) => name !== ownName);
    const isValue = ['String', 'PropertyName', 'Number', 'True', 'False', 'Null'].includes(innerNode.name);

    return { path, kind, node: isValue ? innerNode : undefined, names };
  }

  #getPropertyName(state: EditorState, property: SyntaxNode): string {
    const name = property.getChild('PropertyName');

    return name === null ? '' : this.#getText(state, name);
  }

  #getText(state: EditorState, node: SyntaxNode): string {
    return state.sliceDoc(node.from, node.to).replace(/^"|"$/g, '');
  }

  #findSetting(path: readonly string[]): Setting | undefined {
    let setting: Setting | undefined = { type: { kind: ValueKind.Struct, resolve: () => this.#root } };

    for (const name of path) {
      if (setting === undefined) return undefined;

      const type = this.#unwrapNullable(setting.type);

      if (type.kind === ValueKind.List && name === '*') setting = { type: type.item };
      else if (type.kind === ValueKind.Record) setting = { type: type.value };
      else {
        const field = this.#getFields(type).find((candidate) => candidate.property === name);

        setting = field === undefined ? undefined : { type: field.type, field };
      }
    }

    return setting;
  }

  #findDefault(path: readonly string[]): JsonValue | undefined {
    return path.length === 0 ? this.#defaults : (get(this.#defaults, path) as JsonValue | undefined);
  }

  #unwrapNullable(type: ValueType): ValueType {
    return type.kind === ValueKind.Nullable ? this.#unwrapNullable(type.value) : type;
  }

  #getFields(type: ValueType): readonly FieldMetadata[] {
    const struct = this.#unwrapNullable(type);

    return struct.kind === ValueKind.Struct ? struct.resolve().fields : [];
  }

  #findEnumeration(type: ValueType | undefined): EnumerationMetadata | undefined {
    const enumeration = type === undefined ? undefined : this.#unwrapNullable(type);

    return enumeration?.kind === ValueKind.Enumeration ? enumeration.resolve() : undefined;
  }

  #getMemberTexts(enumeration: EnumerationMetadata | undefined): [string, MemberMetadata][] {
    if (enumeration === undefined) return [];

    return enumeration.members.map((member) => [JsonEnumerationCodec.getMemberText(enumeration, member), member]);
  }

  #findMember(type: ValueType | undefined, text: string): MemberMetadata | undefined {
    return this.#getMemberTexts(this.#findEnumeration(type)).find(([other]) => other === text)?.[1];
  }

  #describeType(type: ValueType): string {
    switch (type.kind) {
      case ValueKind.Nullable:
        return `${this.#describeType(type.value)} | null`;
      case ValueKind.Bool:
        return 'boolean';
      case ValueKind.Enumeration:
        return this.#getMemberTexts(type.resolve())
          .map(([text]) => JSON.stringify(text))
          .join(' | ');
      case ValueKind.List:
        return `${this.#describeType(type.item)}[]`;
      case ValueKind.Record:
      case ValueKind.Struct:
      case ValueKind.Union:
        return 'object';
      default:
        return ValueKind[type.kind].toLowerCase();
    }
  }

  #getDescription(field: FieldMetadata): string | undefined {
    const type = this.#unwrapNullable(field.type);
    const typeDocs =
      type.kind === ValueKind.Struct || type.kind === ValueKind.Enumeration ? type.resolve().docs : undefined;

    return (field.docs ?? typeDocs)?.replaceAll('\n', ' ');
  }
}
