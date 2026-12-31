import type { ComponentChildren } from 'preact';

export function Note({ children }: { children: ComponentChildren }) {
  return <p class="note indented">{children}</p>;
}
