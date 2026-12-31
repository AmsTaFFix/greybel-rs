// Reads Doom's WAD format: the lump directory, pictures (patches), flats,
// composite wall textures, the palettes and light tables, and a map's lumps.

import { readFileSync } from "node:fs";

export const TRANSPARENT = -1;

/** Palette indexes row by row, TRANSPARENT where nothing is drawn. */
export type Picture = {
  width: number;
  height: number;
  /** The picture's offset: the pixel a sprite stands on, or where the status bar places it. */
  left: number;
  top: number;
  pixels: Int16Array;
};

type Lump = { name: string; offset: number; size: number };

export class Wad {
  readonly data: Buffer;
  readonly lumps: Lump[] = [];

  constructor(path: string) {
    this.data = readFileSync(path);

    const kind = this.data.toString("latin1", 0, 4);

    if (kind !== "IWAD" && kind !== "PWAD") {
      throw new Error(`${path} isn't a WAD file.`);
    }

    const count = this.data.readInt32LE(4);
    const directory = this.data.readInt32LE(8);

    for (let index = 0; index < count; index++) {
      const entry = directory + index * 16;

      this.lumps.push({
        offset: this.data.readInt32LE(entry),
        size: this.data.readInt32LE(entry + 4),
        name: readName(this.data, entry + 8),
      });
    }
  }

  has(name: string): boolean {
    return this.lumps.some((lump) => lump.name === name);
  }

  /** The last lump of the name; inside a namespace, such as "S" for S_START to S_END, only lumps between its markers. */
  find(name: string, namespace?: string): Buffer | null {
    let isInside = namespace === undefined;
    let match: Lump | null = null;

    for (const lump of this.lumps) {
      const marker = /^([A-Z])\1?_(START|END)$/.exec(lump.name);

      if (namespace !== undefined && marker !== null) {
        isInside = marker[2] === "START" && marker[1] === namespace;
      } else if (isInside && lump.name === name) {
        match = lump;
      }
    }

    return match && this.data.subarray(match.offset, match.offset + match.size);
  }

  require(name: string, namespace?: string): Buffer {
    const lump = this.find(name, namespace);

    if (lump === null) {
      throw new Error(`The WAD has no ${name} lump.`);
    }

    return lump;
  }

  /** The names of the lumps between a namespace's markers, in directory order. */
  namespace(namespace: string): string[] {
    const names: string[] = [];
    let isInside = false;

    for (const lump of this.lumps) {
      const marker = /^([A-Z])\1?_(START|END)$/.exec(lump.name);

      if (marker !== null) {
        isInside = marker[2] === "START" && marker[1] === namespace;
      } else if (isInside && lump.size > 0) {
        names.push(lump.name);
      }
    }

    return names;
  }

  /** PLAYPAL's palettes, each 256 colours as 0xRRGGBB. */
  palettes(): Int32Array[] {
    const lump = this.require("PLAYPAL");
    const palettes: Int32Array[] = [];

    for (let start = 0; start + 768 <= lump.length; start += 768) {
      const colors = new Int32Array(256);

      for (let index = 0; index < 256; index++) {
        const at = start + index * 3;

        colors[index] = (lump[at] << 16) | (lump[at + 1] << 8) | lump[at + 2];
      }

      palettes.push(colors);
    }

    return palettes;
  }

  /** COLORMAP's light tables, each mapping 256 palette indexes to darker ones. */
  colormaps(): Uint8Array[] {
    const lump = this.require("COLORMAP");
    const maps: Uint8Array[] = [];

    for (let start = 0; start + 256 <= lump.length; start += 256) {
      maps.push(Uint8Array.from(lump.subarray(start, start + 256)));
    }

    return maps;
  }

  /** A picture in Doom's patch format: per column a list of posts of pixels. */
  picture(name: string, namespace?: string): Picture {
    const lump = this.require(name, namespace);
    const width = lump.readUInt16LE(0);
    const height = lump.readUInt16LE(2);
    const pixels = new Int16Array(width * height).fill(TRANSPARENT);

    for (let x = 0; x < width; x++) {
      let at = lump.readUInt32LE(8 + x * 4);
      let top = -1;

      while (lump[at] !== 0xff) {
        const delta = lump[at];
        const length = lump[at + 1];

        // In pictures taller than 254 rows a post's top counts from the previous post.
        top = delta <= top ? top + delta : delta;
        for (let row = 0; row < length; row++) {
          if (top + row < height) {
            pixels[(top + row) * width + x] = lump[at + 3 + row];
          }
        }

        at += length + 4;
      }
    }

    return {
      width,
      height,
      left: lump.readInt16LE(4),
      top: lump.readInt16LE(6),
      pixels,
    };
  }

  flat(name: string): Picture {
    const lump = this.require(name, "F");

    return {
      width: 64,
      height: 64,
      left: 0,
      top: 0,
      pixels: Int16Array.from(lump.subarray(0, 4096)),
    };
  }

  /** The wall textures of TEXTURE1 and TEXTURE2: name, size and the patches drawn into them. */
  textureDefinitions(): Map<string, TextureDefinition> {
    const names = this.require("PNAMES");
    const patchNames = Array.from(
      { length: names.readInt32LE(0) },
      (_, index) => readName(names, 4 + index * 8),
    );
    const definitions = new Map<string, TextureDefinition>();

    for (const list of ["TEXTURE1", "TEXTURE2"]) {
      const lump = this.find(list);

      if (lump === null) {
        continue;
      }

      for (let index = 0; index < lump.readInt32LE(0); index++) {
        const entry = lump.readInt32LE(4 + index * 4);
        const patches: TextureDefinition["patches"] = [];

        for (let patch = 0; patch < lump.readInt16LE(entry + 20); patch++) {
          const record = entry + 22 + patch * 10;

          patches.push({
            x: lump.readInt16LE(record),
            y: lump.readInt16LE(record + 2),
            name: patchNames[lump.readInt16LE(record + 4)],
          });
        }

        definitions.set(readName(lump, entry), {
          width: lump.readInt16LE(entry + 12),
          height: lump.readInt16LE(entry + 14),
          patches,
        });
      }
    }

    return definitions;
  }

  /** A wall texture with its patches drawn in; pixels no patch covers stay transparent. */
  texture(definition: TextureDefinition): Picture {
    const texture: Picture = {
      width: definition.width,
      height: definition.height,
      left: 0,
      top: 0,
      pixels: new Int16Array(definition.width * definition.height).fill(
        TRANSPARENT,
      ),
    };

    for (const patch of definition.patches) {
      const namespace = this.find(patch.name, "P") !== null ? "P" : undefined;

      draw(texture, this.picture(patch.name, namespace), patch.x, patch.y);
    }

    return texture;
  }

  /** The lumps of a map, such as E1M1 or MAP01, by name, or null when the WAD has no such map. */
  mapLumps(map: string): Map<string, Buffer> | null {
    const start = this.lumps.findIndex((lump) => lump.name === map);

    if (start < 0) {
      return null;
    }

    const lumps = new Map<string, Buffer>();

    for (const lump of this.lumps.slice(start + 1, start + 11)) {
      lumps.set(
        lump.name,
        this.data.subarray(lump.offset, lump.offset + lump.size),
      );
    }

    return lumps;
  }
}

export type TextureDefinition = {
  width: number;
  height: number;
  patches: { x: number; y: number; name: string }[];
};

export function readName(data: Buffer, at: number): string {
  return data
    .toString("latin1", at, at + 8)
    .replace(/\0.*$/s, "")
    .toUpperCase();
}

/** Draws a picture into another with its top left at x, y, skipping transparent pixels. */
export function draw(
  target: Picture,
  picture: Picture,
  x: number,
  y: number,
): void {
  for (let row = 0; row < picture.height; row++) {
    const ty = y + row;

    if (ty < 0 || ty >= target.height) {
      continue;
    }

    for (let column = 0; column < picture.width; column++) {
      const tx = x + column;
      const index = picture.pixels[row * picture.width + column];

      if (index !== TRANSPARENT && tx >= 0 && tx < target.width) {
        target.pixels[ty * target.width + tx] = index;
      }
    }
  }
}
