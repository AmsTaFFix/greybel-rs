import { Echo } from '../io.generated.js';

const MASK_CHARACTER = '*';

export function formatEcho(line: string, echo: Echo): string {
  switch (echo) {
    case Echo.Visible:
      return line;
    case Echo.Masked:
      return MASK_CHARACTER.repeat([...line].length);
    case Echo.Hidden:
      return '';
  }
}
