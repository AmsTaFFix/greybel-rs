import type { ComponentChildren } from 'preact';

import { Icon, type IconName } from './icon';

export interface SelectOption {
  readonly value: string;
  readonly label: string;
}

export function SelectRow({
  icon,
  label,
  value,
  options,
  title,
  actions,
  onSelect
}: {
  icon: IconName;
  label: string;
  value: string;
  options: readonly SelectOption[];
  title?: string;
  actions?: ComponentChildren;
  onSelect: (value: string) => void;
}) {
  return (
    <li class="row" title={title}>
      <div class="row-line">
        <label class="row-content">
          <span class="row-icon">
            <Icon name={icon} />
          </span>
          <span class="row-label">{label}</span>
          <select class="row-select" value={value} onChange={(event) => onSelect(event.currentTarget.value)}>
            {options.map((option) => (
              <option key={option.value} value={option.value}>
                {option.label}
              </option>
            ))}
          </select>
        </label>
        {actions === undefined ? null : <span class="row-actions">{actions}</span>}
      </div>
    </li>
  );
}
