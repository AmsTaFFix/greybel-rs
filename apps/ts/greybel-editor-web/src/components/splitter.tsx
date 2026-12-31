import { useRef } from 'preact/hooks';

import { useServices } from './services.js';

const STEP = 16;

export interface SplitterConfiguration {
  readonly name: string;
  readonly axis: 'x' | 'y';
  readonly side: 'before' | 'after';
  readonly min: number;
}

export function Splitter({ name, axis, side, min }: SplitterConfiguration) {
  const ref = useRef<HTMLDivElement>(null);
  const { layout } = useServices();

  const getNeighbours = () => {
    const element = ref.current;
    const previousElement = element?.previousElementSibling;
    const nextElement = element?.nextElementSibling;

    if (!(previousElement instanceof HTMLElement) || !(nextElement instanceof HTMLElement)) return undefined;

    return side === 'before'
      ? { target: previousElement, otherNeighbour: nextElement }
      : { target: nextElement, otherNeighbour: previousElement };
  };

  const measure = (element: HTMLElement) => {
    const box = element.getBoundingClientRect();

    return axis === 'x' ? box.width : box.height;
  };

  const resize = (size: number, total: number) => {
    const limit = Math.round(Math.min(Math.max(size, min), Math.max(min, total - min)));

    layout.show(name, limit);

    return limit;
  };

  const onPointerDown = (event: PointerEvent) => {
    const neighbours = getNeighbours();

    if (neighbours === undefined || event.button !== 0) return;
    event.preventDefault();

    const element = event.currentTarget as HTMLElement;
    const startPosition = axis === 'x' ? event.clientX : event.clientY;
    const startSize = measure(neighbours.target);
    const total = startSize + measure(neighbours.otherNeighbour);
    const direction = side === 'before' ? 1 : -1;
    let size = startSize;

    const onPointerMove = (move: PointerEvent) => {
      const position = axis === 'x' ? move.clientX : move.clientY;

      size = resize(startSize + (position - startPosition) * direction, total);
    };

    const onPointerUp = () => {
      element.removeEventListener('pointermove', onPointerMove);
      element.removeEventListener('pointerup', onPointerUp);
      element.removeEventListener('pointercancel', onPointerUp);
      element.classList.remove('dragging');
      layout.store(name, size);
    };

    element.setPointerCapture(event.pointerId);
    element.classList.add('dragging');
    element.addEventListener('pointermove', onPointerMove);
    element.addEventListener('pointerup', onPointerUp);
    element.addEventListener('pointercancel', onPointerUp);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const keys = axis === 'x' ? ['ArrowLeft', 'ArrowRight'] : ['ArrowUp', 'ArrowDown'];
    const index = keys.indexOf(event.key);
    const neighbours = getNeighbours();

    if (index < 0 || neighbours === undefined) return;
    event.preventDefault();

    const direction = (index === 0 ? -1 : 1) * (side === 'before' ? 1 : -1);
    const size = measure(neighbours.target);

    layout.store(name, resize(size + STEP * direction, size + measure(neighbours.otherNeighbour)));
  };

  return (
    <div
      ref={ref}
      class={`splitter splitter-${axis}`}
      data-name={name}
      role="separator"
      aria-orientation={axis === 'x' ? 'vertical' : 'horizontal'}
      tabIndex={0}
      title="Drag to resize; double-click to reset"
      onPointerDown={onPointerDown}
      onKeyDown={onKeyDown}
      onDblClick={() => layout.reset(name)}
    />
  );
}
