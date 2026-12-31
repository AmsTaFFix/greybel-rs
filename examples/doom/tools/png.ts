// Writes RGBA PNG files with node:zlib, optionally with a grAb chunk: the
// offset chunk Doom editors write, which build.pack reads as the image's pivot.

import { writeFileSync } from "node:fs";
import { deflateSync } from "node:zlib";

import { TRANSPARENT, type Picture } from "./wad.ts";

const CRC_TABLE = Array.from({ length: 256 }, (_, index) => {
  let value = index;

  for (let bit = 0; bit < 8; bit++) {
    value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1;
  }

  return value >>> 0;
});

function crc32(data: Buffer): number {
  let crc = 0xffffffff;

  for (const byte of data) {
    crc = CRC_TABLE[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  }

  return (crc ^ 0xffffffff) >>> 0;
}

function chunk(kind: string, data: Buffer): Buffer {
  const body = Buffer.concat([Buffer.from(kind, "latin1"), data]);
  const length = Buffer.alloc(4);
  const crc = Buffer.alloc(4);

  length.writeUInt32BE(data.length);
  crc.writeUInt32BE(crc32(body));

  return Buffer.concat([length, body, crc]);
}

/** Writes a picture in the palette's colours; with `pivot`, its offset becomes the image's pivot. */
export function writePng(
  path: string,
  picture: Picture,
  palette: Int32Array,
  pivot: boolean,
): void {
  const header = Buffer.alloc(13);

  header.writeUInt32BE(picture.width, 0);
  header.writeUInt32BE(picture.height, 4);
  header.set([8, 6, 0, 0, 0], 8);

  const parts = [
    Buffer.from("\x89PNG\r\n\x1a\n", "latin1"),
    chunk("IHDR", header),
  ];

  if (pivot) {
    const offset = Buffer.alloc(8);

    offset.writeInt32BE(picture.left, 0);
    offset.writeInt32BE(picture.top, 4);
    parts.push(chunk("grAb", offset));
  }

  const raw = Buffer.alloc(picture.height * (1 + picture.width * 4));

  for (let y = 0; y < picture.height; y++) {
    const row = y * (1 + picture.width * 4);

    for (let x = 0; x < picture.width; x++) {
      const index = picture.pixels[y * picture.width + x];

      if (index === TRANSPARENT) {
        continue;
      }

      const color = palette[index];

      raw.set(
        [color >> 16, (color >> 8) & 0xff, color & 0xff, 255],
        row + 1 + x * 4,
      );
    }
  }

  parts.push(
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  );
  writeFileSync(path, Buffer.concat(parts));
}
