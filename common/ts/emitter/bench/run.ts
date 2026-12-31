import { bench, group, run, summary } from "mitata";
import { groups } from "./groups.js";

const filters = process.argv.slice(2).map((filter) => filter.toLowerCase());

function include(label: string): boolean {
  return (
    filters.length === 0 ||
    filters.some((filter) => label.toLowerCase().includes(filter))
  );
}

for (const { name, cases } of groups) {
  const selectedCases = cases.filter((entry) => include(`${name} / ${entry.name}`));

  if (selectedCases.length === 0) continue;

  group(name, () => {
    summary(() => {
      for (const entry of selectedCases) bench(entry.name, entry.prepare());
    });
  });
}

await run();
