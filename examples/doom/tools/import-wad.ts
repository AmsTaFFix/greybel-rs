// Converts a Doom IWAD into the example's art and data:
//
//   node tools/import-wad.ts <wad> [--map E1M1] [--default]
//
// Without --default it writes art-wad/ (PNG files for build.pack) and
// assets-wad/ (map and text data for build.assets), which the `wad` profile of
// greybel.json uses and git ignores. --default regenerates the committed
// Freedoom set in art/ and assets/ from freedoom1.wad, with Freedoom's licence
// (COPYING.txt of Freedoom's release, or FREEDOOM-COPYING.txt, next to the
// WAD) copied into both folders.

import {
  copyFileSync,
  existsSync,
  mkdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";

import { convertMap } from "./map.ts";
import { writePng } from "./png.ts";
import { TextArt } from "./text-art.ts";
import { TRANSPARENT, Wad, type Picture } from "./wad.ts";

const ROOT = join(import.meta.dirname, "..");
// Grey Hack takes at most 160,000 characters per file.
const FILE_LIMIT = 150000;
// Doom's pixels are 1.2 times as tall as wide; the scene renderer stretches
// heights by 1.2, so wall textures are stretched by as much.
const WALL_STRETCH = 1.2;

// The sprites the game shows, by Doom's four-letter sprite names: weapons in
// the player's view, monsters, missiles and effects, items and decorations.
const WEAPON_SPRITES = [
  "PUNG",
  "SAWG",
  "PISG",
  "PISF",
  "SHTG",
  "SHTF",
  "CHGG",
  "CHGF",
  "MISG",
  "MISF",
  "PLSG",
  "PLSF",
];
const THING_SPRITES = [
  "POSS",
  "SPOS",
  "TROO",
  "SARG",
  "BAL1",
  "MISL",
  "PLSS",
  "PLSE",
  "PUFF",
  "BLUD",
  "BEXP",
  "CLIP",
  "AMMO",
  "SHEL",
  "SBOX",
  "ROCK",
  "BROK",
  "CELL",
  "CELP",
  "BPAK",
  "STIM",
  "MEDI",
  "SOUL",
  "BON1",
  "BON2",
  "ARM1",
  "ARM2",
  "PSTR",
  "SHOT",
  "MGUN",
  "LAUN",
  "PLAS",
  "CSAW",
  "BKEY",
  "YKEY",
  "RKEY",
  "BSKU",
  "YSKU",
  "RSKU",
  "BAR1",
  "PLAY",
  "POL1",
  "POL2",
  "POL3",
  "POL4",
  "POL5",
  "POL6",
  "COL1",
  "COL2",
  "COL3",
  "COL4",
  "COL5",
  "COL6",
  "CAND",
  "CBRA",
  "TRE1",
  "TRE2",
  "SMIT",
  "ELEC",
  "COLU",
  "TBLU",
  "TGRN",
  "TRED",
  "SMBT",
  "SMGT",
  "SMRT",
  "GOR1",
  "GOR2",
  "GOR3",
  "GOR4",
  "GOR5",
  "CEYE",
  "FSKU",
];
// Only these frames of a sprite; the others have all of theirs: the player
// sprite only for the dead player and the gibs.
const SPRITE_FRAMES: Record<string, string> = { PLAY: "NW" };
const STATUS_BAR = [
  "STBAR",
  "STARMS",
  "STTPRCNT",
  "STTMINUS",
  "STFGOD0",
  "STFDEAD0",
  ...range(10).flatMap((n) => [`STTNUM${n}`, `STYSNUM${n}`, `STGNUM${n}`]),
  ...range(6).map((n) => `STKEYS${n}`),
  ...range(5).flatMap((pain) => [
    ...range(3).map((look) => `STFST${pain}${look}`),
    `STFTL${pain}0`,
    `STFTR${pain}0`,
    `STFOUCH${pain}`,
    `STFEVL${pain}`,
    `STFKILL${pain}`,
  ]),
  // Doom's small font, for messages.
  ...range(63).map((n) => `STCFN${String(33 + n).padStart(3, "0")}`),
];
const SKY = "SKY1";

function range(count: number): number[] {
  return Array.from({ length: count }, (_, index) => index);
}

function main(): void {
  const args = process.argv.slice(2);
  const isDefault = args.includes("--default");
  const mapIndex = args.indexOf("--map");
  const wadPath = args.find(
    (arg, index) =>
      !arg.startsWith("--") && (mapIndex < 0 || index !== mapIndex + 1),
  );

  if (wadPath === undefined) {
    console.error(
      "Usage: node tools/import-wad.ts <wad> [--map E1M1] [--default]",
    );
    process.exit(1);
  }

  const wad = new Wad(wadPath);
  const licence =
    ["FREEDOOM-COPYING.txt", "COPYING.txt"]
      .map((name) => join(dirname(wadPath), name))
      .find((path) => existsSync(path)) ?? "";

  if (isDefault && !(wad.has("FREEDOOM") && licence !== "")) {
    throw new Error(
      "--default converts freedoom1.wad, with Freedoom's COPYING.txt in its folder.",
    );
  }

  const mapName =
    mapIndex >= 0
      ? args[mapIndex + 1].toUpperCase()
      : ["E1M1", "MAP01"].find((name) => wad.has(name));
  const mapLumps = mapName === undefined ? null : wad.mapLumps(mapName);

  if (mapName === undefined || mapLumps === null) {
    throw new Error("The WAD has no such map; choose one with --map.");
  }

  const art = join(ROOT, isDefault ? "art" : "art-wad");
  const assets = join(ROOT, isDefault ? "assets" : "assets-wad");

  for (const folder of [art, assets]) {
    rmSync(folder, { recursive: true, force: true });
  }

  for (const folder of ["walls", "flats", "sprites", "weapons", "hud", "sky"]) {
    mkdirSync(join(art, folder), { recursive: true });
  }

  mkdirSync(join(assets, "text"), { recursive: true });

  const palettes = wad.palettes();
  const palette = palettes[0];

  // The palette of build.pack: Doom's 256 colours and, at 256, transparent.
  writeFileSync(
    join(art, "palette.txt"),
    [...palette].map(hex).join("\n") + "\n00000000\n",
  );

  const text = new TextArt(palette);
  const counts: Record<string, number> = {};
  const save = (
    group: string,
    name: string,
    picture: Picture,
    options: {
      pivot: boolean;
      halve: boolean;
      blurLevels?: number;
      scene?: Picture;
    },
  ): void => {
    writePng(
      join(art, group, `${name}.png`),
      options.scene ?? picture,
      palette,
      options.pivot,
    );
    text.add(group, name, picture, options.halve, options.blurLevels);
    counts[group] = (counts[group] ?? 0) + 1;
  };

  const map = convertMap(mapLumps, mapName);

  writeParts(join(assets, "map"), map);

  // Wall textures the map names, with the other picture of each switch.
  const definitions = wad.textureDefinitions();
  const walls = new Set<string>();
  const flats = new Set<string>();

  for (const record of map) {
    const fields = record.split(" ");

    if (fields[0] === "D") {
      for (const name of fields.slice(4)) {
        if (name !== "-") {
          walls.add(name);
        }
      }
    } else if (fields[0] === "S") {
      flats.add(fields[3]);
      flats.add(fields[4]);
    }
  }

  for (const name of [...walls]) {
    const other = name.startsWith("SW1")
      ? `SW2${name.slice(3)}`
      : name.startsWith("SW2")
        ? `SW1${name.slice(3)}`
        : null;

    if (other !== null && definitions.has(other)) {
      walls.add(other);
    }
  }

  for (const name of [...walls].sort()) {
    const definition = definitions.get(name);

    if (definition === undefined) {
      console.warn(`The WAD has no texture ${name}.`);
      continue;
    }

    const texture = wad.texture(definition);

    save("walls", name, texture, {
      pivot: false,
      halve: true,
      blurLevels: 1,
      scene: stretchRows(texture, WALL_STRETCH),
    });
  }

  for (const name of [...flats].sort()) {
    if (name === "F_SKY1") {
      continue;
    }

    save("flats", name, wad.flat(name), {
      pivot: false,
      halve: true,
      blurLevels: 2,
    });
  }

  // Sprites: lump NAMEfr is frame f seen from rotation r (0 for every
  // direction), and an optional second pair NAMEfrFR shows frame F from
  // rotation R mirrored.
  const sprites: string[] = [];
  const spriteNames = new Set([...WEAPON_SPRITES, ...THING_SPRITES]);

  for (const lump of [...new Set(wad.namespace("S"))].sort()) {
    const prefix = lump.slice(0, 4);

    if (!spriteNames.has(prefix)) {
      continue;
    }

    const frame_filter = SPRITE_FRAMES[prefix];
    const views = [[lump[4], lump[5], 0]];

    if (lump.length === 8) {
      views.push([lump[6], lump[7], 1]);
    }

    const views_to_write = views.filter(
      ([frame]) =>
        frame_filter === undefined || frame_filter.includes(frame as string),
    );

    if (views_to_write.length === 0) {
      continue;
    }

    for (const [frame, rotation, is_mirrored] of views_to_write) {
      sprites.push(`${prefix} ${frame} ${rotation} ${lump} ${is_mirrored}`);
    }

    const group = WEAPON_SPRITES.includes(prefix) ? "weapons" : "sprites";

    save(group, lump, wad.picture(lump, "S"), { pivot: true, halve: true });
  }

  writeFileSync(join(assets, "sprites.txt"), sprites.join("\n") + "\n");

  for (const name of STATUS_BAR) {
    if (!wad.has(name)) {
      console.warn(`The WAD has no status bar picture ${name}.`);
      continue;
    }

    save("hud", name, wad.picture(name), { pivot: true, halve: false });
  }

  // The sky: the scene shows it as a background of one texel per scene pixel,
  // 256 texels per 90 degrees on the 640-pixel view (2.5 times as wide) and
  // 2.4 scene pixels per Doom row; the rich text at half size.
  const skyDefinition = definitions.get(SKY);

  if (skyDefinition === undefined) {
    throw new Error(`The WAD has no texture ${SKY}.`);
  }

  const sky = wad.texture(skyDefinition);

  save("sky", SKY, sky, {
    pivot: false,
    halve: true,
    scene: scale(sky, 2.5, 2.4),
  });

  // Doom's 14 palettes (normal, damage and pickup tints, the radiation suit)
  // and its 34 light tables.
  const colors = [
    ...palettes.map((colors) => `P ${[...colors].map(hex).join(" ")}`),
    ...wad.colormaps().map((map) => `C ${[...map].join(" ")}`),
  ];

  writeFileSync(join(assets, "colors.txt"), colors.join("\n") + "\n");
  writeParts(join(assets, "text", "art"), text.lines);

  if (isDefault) {
    copyFileSync(licence, join(art, "FREEDOOM-COPYING.txt"));
    copyFileSync(licence, join(assets, "FREEDOOM-COPYING.txt"));
  }

  const pictures = Object.entries(counts)
    .map(([group, count]) => `${count} ${group}`)
    .join(", ");

  console.log(
    `${mapName}: ${map.length} map records; ${pictures}; ${sprites.length} sprite views.`,
  );
  console.log(`Wrote ${art} and ${assets}.`);
}

function hex(color: number): string {
  return color.toString(16).padStart(6, "0");
}

/** Writes lines into files name.0.txt, name.1.txt and so on of at most FILE_LIMIT characters. */
function writeParts(base: string, lines: string[]): void {
  let part: string[] = [];
  let size = 0;
  let index = 0;
  const flush = (): void => {
    writeFileSync(`${base}.${index}.txt`, part.join("\n") + "\n");
    index++;
    part = [];
    size = 0;
  };

  for (const line of lines) {
    if (size + line.length + 1 > FILE_LIMIT && part.length > 0) {
      flush();
    }

    part.push(line);
    size += line.length + 1;
  }

  flush();
}

function stretchRows(picture: Picture, factor: number): Picture {
  return scale(picture, 1, factor);
}

/** The picture scaled by nearest pixels. */
function scale(picture: Picture, factorX: number, factorY: number): Picture {
  const width = Math.round(picture.width * factorX);
  const height = Math.round(picture.height * factorY);
  const pixels = new Int16Array(width * height).fill(TRANSPARENT);

  for (let y = 0; y < height; y++) {
    const sy = Math.min(picture.height - 1, Math.floor((y + 0.5) / factorY));

    for (let x = 0; x < width; x++) {
      const sx = Math.min(picture.width - 1, Math.floor((x + 0.5) / factorX));

      pixels[y * width + x] = picture.pixels[sy * picture.width + sx];
    }
  }

  return { width, height, left: picture.left, top: picture.top, pixels };
}

main();
