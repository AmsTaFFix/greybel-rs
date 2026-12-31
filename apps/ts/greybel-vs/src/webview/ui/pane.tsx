import type { ComponentChildren } from 'preact';

import { Icon } from './icon';

export function Pane({
  title,
  actions,
  hasCollapsedBody = false,
  onToggle,
  children
}: {
  title: string;
  actions?: ComponentChildren;
  hasCollapsedBody?: boolean;
  onToggle?: () => void;
  children: ComponentChildren;
}) {
  return (
    <section class={hasCollapsedBody ? 'pane collapsed' : 'pane'} aria-label={title}>
      <header class="pane-header">
        {onToggle === undefined ? (
          <h2 class="pane-title">{title}</h2>
        ) : (
          <button class="pane-toggle" aria-expanded={!hasCollapsedBody} onClick={onToggle}>
            <Icon name={hasCollapsedBody ? 'chevron-right' : 'chevron-down'} />
            <h2 class="pane-title">{title}</h2>
          </button>
        )}
        {actions === undefined || hasCollapsedBody ? null : <div class="pane-actions">{actions}</div>}
      </header>
      {hasCollapsedBody ? null : <div class="pane-body">{children}</div>}
    </section>
  );
}
