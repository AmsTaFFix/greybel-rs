export enum ReferenceTab {
  Api = 'api',
  Guide = 'guide',
  Libraries = 'libraries'
}

const TITLES: Record<ReferenceTab, string> = {
  [ReferenceTab.Api]: 'API reference',
  [ReferenceTab.Guide]: 'Guide',
  [ReferenceTab.Libraries]: 'Greybel libraries'
};

export function Tabs({ tab, onSelect }: { tab: ReferenceTab; onSelect: (tab: ReferenceTab) => void }) {
  return (
    <div class="tabs" role="tablist">
      {Object.values(ReferenceTab).map((each) => (
        <button
          type="button"
          role="tab"
          class="tab"
          id={`tab-${each}`}
          aria-selected={each === tab}
          aria-controls={`panel-${each}`}
          onClick={() => onSelect(each)}
        >
          {TITLES[each]}
        </button>
      ))}
    </div>
  );
}

export function TabChoices({ tab, onSelect }: { tab: ReferenceTab; onSelect: (tab: ReferenceTab) => void }) {
  return (
    <div class="tab-choices">
      {Object.values(ReferenceTab).map((each) => (
        <button
          type="button"
          class="tab-choice"
          aria-current={each === tab ? 'page' : undefined}
          onClick={() => onSelect(each)}
        >
          {TITLES[each]}
        </button>
      ))}
    </div>
  );
}
