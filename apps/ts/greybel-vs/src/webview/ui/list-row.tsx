import type { ComponentChildren } from 'preact';

import { Icon, type IconName } from './icon';

export function ListRow({
  icon,
  iconClass,
  hasSpinAnimation = false,
  label,
  description,
  title,
  actions,
  details,
  onClick,
  isExpanded
}: {
  icon: IconName;
  iconClass?: string;
  hasSpinAnimation?: boolean;
  label: string;
  description?: string;
  title?: string;
  actions?: ComponentChildren;
  details?: ComponentChildren;
  onClick?: () => void;
  isExpanded?: boolean;
}) {
  const content = (
    <>
      <span class={iconClass === undefined ? 'row-icon' : `row-icon ${iconClass}`}>
        <Icon name={icon} hasSpinAnimation={hasSpinAnimation} />
      </span>
      <span class="row-label">{label}</span>
      {description === undefined ? null : <span class="row-description">{description}</span>}
    </>
  );

  return (
    <li class="row" title={title}>
      <div class="row-line">
        {onClick === undefined ? (
          <div class="row-content">{content}</div>
        ) : (
          <button class="row-content" onClick={onClick} aria-expanded={isExpanded}>
            {content}
          </button>
        )}
        {actions === undefined ? null : <span class="row-actions">{actions}</span>}
      </div>
      {isExpanded === false ? null : details}
    </li>
  );
}
