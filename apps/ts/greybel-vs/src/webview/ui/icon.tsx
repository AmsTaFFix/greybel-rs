export function Icon({ name, hasSpinAnimation = false }: { name: string; hasSpinAnimation?: boolean }) {
  return <i class={`codicon codicon-${name}${hasSpinAnimation ? ' codicon-modifier-spin' : ''}`} aria-hidden="true" />;
}

export function IconButton({
  icon,
  label,
  isInactive = false,
  hasSpinAnimation = false,
  onClick
}: {
  icon: string;
  label: string;
  isInactive?: boolean;
  hasSpinAnimation?: boolean;
  onClick: () => void;
}) {
  return (
    <button class="icon-button" title={label} aria-label={label} disabled={isInactive} onClick={onClick}>
      <Icon name={icon} hasSpinAnimation={hasSpinAnimation} />
    </button>
  );
}
