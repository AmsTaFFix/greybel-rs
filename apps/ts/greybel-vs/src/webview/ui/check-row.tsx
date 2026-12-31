export function CheckRow({
  label,
  isChecked,
  isInactive = false,
  title,
  onChange
}: {
  label: string;
  isChecked: boolean;
  isInactive?: boolean;
  title?: string;
  onChange: (isChecked: boolean) => void;
}) {
  return (
    <li class="row" title={title}>
      <div class="row-line">
        <label class="row-content">
          <span class="row-icon">
            <input
              type="checkbox"
              checked={isChecked}
              disabled={isInactive}
              onChange={(event) => onChange(event.currentTarget.checked)}
            />
          </span>
          <span class="row-label">{label}</span>
        </label>
      </div>
    </li>
  );
}
