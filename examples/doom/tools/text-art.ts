// The rich-text renderer's pictures as text: one picture per line,
// `group name width height pivot_x pivot_y pixels`, the pixels column by
// column with one character each (U+4000 + palette index, U+4100 where
// nothing is drawn), so a texture column is one string slice and a texel one
// index. A rich-text cell stands for 2.5 of Doom's pixels, so most pictures are
// stored at half size: each texel the average colour of 2 x 2 pixels.
//
// Textures seen from afar cover several texels per cell, and one texel picked
// per cell flickers as the camera moves. For them a texture also has blurred
// versions of the same size, group + level, such as `flats1`: level n
// averages 2^n x 2^n texels around each texel, wrapping around the edges as
// the texture repeats. Being of the same size, they are indexed the same way.

import { TRANSPARENT, type Picture } from "./wad.ts";

const FIRST_CHARACTER = 0x4000;
const CLEAR = String.fromCharCode(FIRST_CHARACTER + 256);

export class TextArt {
  readonly lines: string[] = [];
  private readonly palette: Int32Array;
  private readonly nearest = new Map<number, number>();

  constructor(palette: Int32Array) {
    this.palette = palette;
  }

  /** Adds a picture, with `blurLevels` blurred versions. */
  add(
    group: string,
    name: string,
    picture: Picture,
    halve: boolean,
    blurLevels = 0,
  ): void {
    const output = halve ? this.half(picture) : picture;
    const pivotX = halve ? picture.left / 2 : picture.left;
    const pivotY = halve ? picture.top / 2 : picture.top;

    this.push(group, name, output, pivotX, pivotY);
    for (let level = 1; level <= blurLevels; level++) {
      this.push(
        `${group}${level}`,
        name,
        this.blur(output, 2 ** level),
        pivotX,
        pivotY,
      );
    }
  }

  private push(
    group: string,
    name: string,
    picture: Picture,
    pivotX: number,
    pivotY: number,
  ): void {
    let pixels = "";

    for (let x = 0; x < picture.width; x++) {
      for (let y = 0; y < picture.height; y++) {
        const index = picture.pixels[y * picture.width + x];

        pixels +=
          index === TRANSPARENT
            ? CLEAR
            : String.fromCharCode(FIRST_CHARACTER + index);
      }
    }

    this.lines.push(
      `${group} ${name} ${picture.width} ${picture.height} ${pivotX} ${pivotY} ${pixels}`,
    );
  }

  /** Each texel the average of the size x size texels around it, wrapping; transparent texels stay transparent. */
  private blur(picture: Picture, size: number): Picture {
    const { width, height } = picture;
    const pixels = new Int16Array(width * height).fill(TRANSPARENT);
    const first = -Math.floor((size - 1) / 2);

    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        if (picture.pixels[y * width + x] === TRANSPARENT) {
          continue;
        }

        let count = 0;
        let r = 0;
        let g = 0;
        let b = 0;

        for (let dy = first; dy < first + size; dy++) {
          for (let dx = first; dx < first + size; dx++) {
            const index =
              picture.pixels[
                ((y + dy + height) % height) * width +
                  ((x + dx + width) % width)
              ];

            if (index === TRANSPARENT) {
              continue;
            }

            const color = this.palette[index];

            r += color >> 16;
            g += (color >> 8) & 0xff;
            b += color & 0xff;
            count++;
          }
        }

        pixels[y * width + x] = this.match(
          Math.round(r / count),
          Math.round(g / count),
          Math.round(b / count),
        );
      }
    }

    return { ...picture, pixels };
  }

  /** Half size: each pixel the average of 2 x 2, transparent where fewer than two are drawn. */
  private half(picture: Picture): Picture {
    const width = Math.ceil(picture.width / 2);
    const height = Math.ceil(picture.height / 2);
    const pixels = new Int16Array(width * height).fill(TRANSPARENT);

    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        let count = 0;
        let r = 0;
        let g = 0;
        let b = 0;

        for (const [dx, dy] of [
          [0, 0],
          [1, 0],
          [0, 1],
          [1, 1],
        ]) {
          const sx = Math.min(x * 2 + dx, picture.width - 1);
          const sy = Math.min(y * 2 + dy, picture.height - 1);
          const index = picture.pixels[sy * picture.width + sx];

          if (index === TRANSPARENT) {
            continue;
          }

          const color = this.palette[index];

          r += color >> 16;
          g += (color >> 8) & 0xff;
          b += color & 0xff;
          count++;
        }

        if (count >= 2) {
          pixels[y * width + x] = this.match(
            Math.round(r / count),
            Math.round(g / count),
            Math.round(b / count),
          );
        }
      }
    }

    return {
      width,
      height,
      left: picture.left / 2,
      top: picture.top / 2,
      pixels,
    };
  }

  /** The palette index nearest to a colour. */
  private match(r: number, g: number, b: number): number {
    const key = (r << 16) | (g << 8) | b;
    const cache_entry = this.nearest.get(key);

    if (cache_entry !== undefined) {
      return cache_entry;
    }

    let best = 0;
    let bestDistance = Infinity;

    for (let index = 0; index < 256; index++) {
      const color = this.palette[index];
      const distance =
        ((color >> 16) - r) ** 2 +
        (((color >> 8) & 0xff) - g) ** 2 +
        ((color & 0xff) - b) ** 2;

      if (distance < bestDistance) {
        best = index;
        bestDistance = distance;
      }
    }

    this.nearest.set(key, best);

    return best;
  }
}
