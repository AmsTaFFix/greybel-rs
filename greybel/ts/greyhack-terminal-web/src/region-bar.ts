import type { Region } from './terminal.client.generated.js';

/** Matches `RegionLayout::BAR_HEIGHT` in greybel-terminal-extension. */
export const REGION_BAR_HEIGHT = 16;

/**
 * VS Code's webview hides the WebGL canvas under an opaque element at the vertically mirrored location, so the painters
 * draw the background under the transparent bar element.
 */
export const REGION_BAR_COLOR = { r: 22, g: 22, b: 22 } as const;

/** Dimensions are CSS pixels. */
export interface RegionBarLayout {
  readonly left: number;
  readonly top: number;
  readonly width: number;
  readonly isRegionAbove: boolean;
}

export function getRegionBarLayout(region: Region, canvasWidth: number): RegionBarLayout {
  const isRegionAbove = region.textY > region.y;
  const left = Math.max(region.x, 0);
  const right = Math.min(region.x + region.width, canvasWidth);

  return {
    left,
    top: isRegionAbove ? region.y + region.height : region.y - REGION_BAR_HEIGHT,
    width: Math.max(right - left, 0),
    isRegionAbove
  };
}
