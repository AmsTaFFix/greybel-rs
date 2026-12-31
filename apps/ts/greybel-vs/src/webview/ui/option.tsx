import type { ComponentChildren } from 'preact';

export function Option({
  group,
  label,
  isCurrentChoice,
  isInactive,
  onSelect,
  children
}: {
  group: string;
  label: string;
  isCurrentChoice: boolean;
  isInactive: boolean;
  onSelect: () => void;
  children?: ComponentChildren;
}) {
  return (
    <div class="option">
      <label>
        <input type="radio" name={group} checked={isCurrentChoice} disabled={isInactive} onChange={onSelect} />
        {label}
      </label>
      {children}
    </div>
  );
}
