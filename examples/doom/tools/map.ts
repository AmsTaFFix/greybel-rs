// Converts a map's lumps into the example's map text. Coordinates turn from
// Doom's y-up map into the game's y-down map (y negated, angles clockwise),
// which draws the same picture of the map. The floors and ceilings of the
// scene renderer are the convex pieces of the WAD's own BSP: each subsector
// is the region its nodes' partition lines cut out, clipped by its segs;
// pieces of one sector are then merged while the union stays convex.

type Point = [number, number];

type Seg = { v1: Point; v2: Point; line: number; side: number; u: number };

/** The map as text lines, documented in src/map.src. */
export function convertMap(lumps: Map<string, Buffer>, name: string): string[] {
  const lump = (kind: string): Buffer => {
    const data = lumps.get(kind);

    if (data === undefined) {
      throw new Error(`The map has no ${kind} lump.`);
    }

    return data;
  };

  const records = <T>(
    kind: string,
    size: number,
    read: (data: Buffer, at: number) => T,
  ): T[] => {
    const data = lump(kind);

    return Array.from({ length: Math.floor(data.length / size) }, (_, index) =>
      read(data, index * size),
    );
  };

  const name8 = (data: Buffer, at: number): string =>
    data
      .toString("latin1", at, at + 8)
      .replace(/\0.*$/s, "")
      .toUpperCase() || "-";

  const vertices = records("VERTEXES", 4, (d, at): Point => [
    d.readInt16LE(at),
    d.readInt16LE(at + 2),
  ]);
  const lines = records("LINEDEFS", 14, (d, at) => ({
    v1: d.readUInt16LE(at),
    v2: d.readUInt16LE(at + 2),
    flags: d.readInt16LE(at + 4),
    special: d.readInt16LE(at + 6),
    tag: d.readInt16LE(at + 8),
    front: d.readUInt16LE(at + 10),
    back: d.readUInt16LE(at + 12) === 0xffff ? -1 : d.readUInt16LE(at + 12),
  }));
  const sides = records("SIDEDEFS", 30, (d, at) => ({
    xoff: d.readInt16LE(at),
    yoff: d.readInt16LE(at + 2),
    upper: name8(d, at + 4),
    lower: name8(d, at + 12),
    middle: name8(d, at + 20),
    sector: d.readUInt16LE(at + 28),
  }));
  const sectors = records("SECTORS", 26, (d, at) => ({
    floor: d.readInt16LE(at),
    ceiling: d.readInt16LE(at + 2),
    floorFlat: name8(d, at + 4),
    ceilingFlat: name8(d, at + 12),
    light: d.readInt16LE(at + 20),
    special: d.readInt16LE(at + 22),
    tag: d.readInt16LE(at + 24),
  }));
  const segs = records("SEGS", 12, (d, at): Seg => {
    const line = lines[d.readUInt16LE(at + 6)];
    const side = d.readInt16LE(at + 8);
    const v1 = vertices[d.readUInt16LE(at)];
    const start = vertices[side === 0 ? line.v1 : line.v2];

    return {
      v1,
      v2: vertices[d.readUInt16LE(at + 2)],
      line: d.readUInt16LE(at + 6),
      side,
      u: Math.hypot(v1[0] - start[0], v1[1] - start[1]),
    };
  });
  const subsectors = records("SSECTORS", 4, (d, at) => ({
    count: d.readUInt16LE(at),
    first: d.readUInt16LE(at + 2),
  }));
  const nodes = records("NODES", 28, (d, at) => ({
    x: d.readInt16LE(at),
    y: d.readInt16LE(at + 2),
    dx: d.readInt16LE(at + 4),
    dy: d.readInt16LE(at + 6),
    boxes: [0, 1].map((child) =>
      [0, 1, 2, 3].map((k) => d.readInt16LE(at + 8 + child * 8 + k * 2)),
    ),
    children: [d.readUInt16LE(at + 24), d.readUInt16LE(at + 26)],
  }));
  const things = records("THINGS", 10, (d, at) => ({
    x: d.readInt16LE(at),
    y: d.readInt16LE(at + 2),
    angle: d.readInt16LE(at + 4),
    type: d.readInt16LE(at + 6),
    flags: d.readInt16LE(at + 8),
  }));

  const subsectorSector = subsectors.map(
    (subsector) => sides[seg2side(segs[subsector.first])].sector,
  );

  function seg2side(seg: Seg): number {
    const line = lines[seg.line];

    return seg.side === 0 ? line.front : line.back;
  }

  // Each subsector's region: a box around the map cut by the partition lines
  // on the way down the tree (the front child lies right of its partition in
  // Doom's y-up map), then by the subsector's segs, which have it on their right.
  const xs = vertices.map((v) => v[0]);
  const ys = vertices.map((v) => v[1]);
  const margin = 64;
  const box: Point[] = [
    [Math.min(...xs) - margin, Math.min(...ys) - margin],
    [Math.max(...xs) + margin, Math.min(...ys) - margin],
    [Math.max(...xs) + margin, Math.max(...ys) + margin],
    [Math.min(...xs) - margin, Math.max(...ys) + margin],
  ];
  const regions: Point[][] = new Array(subsectors.length);
  const descend = (child: number, region: Point[]): void => {
    if (child & 0x8000) {
      const index = child & 0x7fff;
      const subsector = subsectors[index];

      for (let k = 0; k < subsector.count; k++) {
        const seg = segs[subsector.first + k];

        region = clipRight(region, seg.v1, [
          seg.v2[0] - seg.v1[0],
          seg.v2[1] - seg.v1[1],
        ]);
      }

      regions[index] = region;

      return;
    }

    const node = nodes[child];
    const origin: Point = [node.x, node.y];

    descend(node.children[0], clipRight(region, origin, [node.dx, node.dy]));
    descend(node.children[1], clipRight(region, origin, [-node.dx, -node.dy]));
  };

  descend(nodes.length > 0 ? nodes.length - 1 : 0x8000, box);

  const flip = (p: Point): Point => [p[0], p[1] === 0 ? 0 : -p[1]];
  const output: string[] = [`M ${name}`];

  for (const sector of sectors) {
    output.push(
      `S ${sector.floor} ${sector.ceiling} ${sector.floorFlat} ${sector.ceilingFlat} ${sector.light} ${sector.special} ${sector.tag}`,
    );
  }

  for (const side of sides) {
    output.push(
      `D ${side.sector} ${side.xoff} ${side.yoff} ${side.upper} ${side.lower} ${side.middle}`,
    );
  }

  for (const line of lines) {
    const [x0, y0] = flip(vertices[line.v1]);
    const [x1, y1] = flip(vertices[line.v2]);

    output.push(
      `L ${x0} ${y0} ${x1} ${y1} ${line.flags} ${line.special} ${line.tag} ${line.front} ${line.back}`,
    );
  }

  for (const seg of segs) {
    const [x0, y0] = flip(seg.v1);
    const [x1, y1] = flip(seg.v2);

    output.push(
      `G ${seg.line} ${seg.side} ${x0} ${y0} ${x1} ${y1} ${round(seg.u)}`,
    );
  }

  subsectors.forEach((subsector, index) => {
    output.push(
      `U ${subsectorSector[index]} ${subsector.first} ${subsector.count}`,
    );
  });
  for (const node of nodes) {
    const children = node.children.map((child) =>
      child & 0x8000 ? -1 - (child & 0x7fff) : child,
    );
    // Doom's boxes are top, bottom, left, right in y-up units.
    const boxes = node.boxes.map((b) => `${b[2]} ${-b[0]} ${b[3]} ${-b[1]}`);

    output.push(
      `N ${node.x} ${-node.y} ${node.dx} ${-node.dy} ${children[0]} ${children[1]} ${boxes[0]} ${boxes[1]}`,
    );
  }

  for (const [sector, polygon] of mergePieces(regions, subsectorSector)) {
    output.push(
      `P ${sector} ${polygon.map((p) => flip(p).map(round).join(" ")).join(" ")}`,
    );
  }

  // REJECT: a bit for each pair of sectors, set when no point of one can see
  // the other; one hex digit per four sectors, the lowest bit first.
  const reject = lumps.get("REJECT");

  if (
    reject !== undefined &&
    reject.length * 8 >= sectors.length * sectors.length
  ) {
    sectors.forEach((_, from) => {
      let digits = "";

      for (let to = 0; to < sectors.length; to += 4) {
        let digit = 0;

        for (let k = 0; k < 4 && to + k < sectors.length; k++) {
          const bit = from * sectors.length + to + k;

          digit |= ((reject[bit >> 3] >> (bit & 7)) & 1) << k;
        }

        digits += digit.toString(16);
      }

      output.push(`R ${from} ${digits}`);
    });
  }

  for (const thing of things) {
    // Exclude extra player starts, deathmatch starts and multiplayer-only things.
    if (
      (thing.type >= 2 && thing.type <= 4) ||
      thing.type === 11 ||
      thing.flags & 16
    ) {
      continue;
    }

    output.push(
      `T ${thing.type} ${thing.x} ${-thing.y} ${(360 - thing.angle) % 360} ${thing.flags & 15}`,
    );
  }

  return output;
}

function round(value: number): number {
  return Math.round(value * 100) / 100;
}

/** The part of a convex polygon right of the line through `origin` along `direction`, in y-up coordinates. */
function clipRight(polygon: Point[], origin: Point, direction: Point): Point[] {
  const side = (p: Point): number =>
    direction[0] * (p[1] - origin[1]) - direction[1] * (p[0] - origin[0]);
  const result: Point[] = [];

  for (let k = 0; k < polygon.length; k++) {
    const a = polygon[k];
    const b = polygon[(k + 1) % polygon.length];
    const sa = side(a);
    const sb = side(b);

    if (sa <= 1e-9) {
      result.push(a);
    }

    if ((sa < -1e-9 && sb > 1e-9) || (sa > 1e-9 && sb < -1e-9)) {
      const t = sa / (sa - sb);

      result.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
    }
  }

  return result;
}

function area(polygon: Point[]): number {
  let sum = 0;

  for (let k = 0; k < polygon.length; k++) {
    const a = polygon[k];
    const b = polygon[(k + 1) % polygon.length];

    sum += a[0] * b[1] - b[0] * a[1];
  }

  return Math.abs(sum) / 2;
}

function hull(points: Point[]): Point[] {
  const vertices_by_position = [...points].sort(
    (a, b) => a[0] - b[0] || a[1] - b[1],
  );
  const cross = (o: Point, a: Point, b: Point): number =>
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const half = (list: Point[]): Point[] => {
    const result: Point[] = [];

    for (const p of list) {
      while (
        result.length >= 2 &&
        cross(result[result.length - 2], result[result.length - 1], p) <= 1e-6
      ) {
        result.pop();
      }

      result.push(p);
    }

    result.pop();

    return result;
  };

  return [
    ...half(vertices_by_position),
    ...half([...vertices_by_position].reverse()),
  ];
}

/**
 * Merges the subsector regions of each sector into fewer convex polygons: two
 * pieces merge when their convex hull has the area of both, so they touch and
 * their union is convex, with at most 64 corners as add_plane takes.
 */
function mergePieces(
  regions: Point[][],
  sectorOf: number[],
): [number, Point[]][] {
  const bySector = new Map<number, Point[][]>();

  regions.forEach((region, index) => {
    if (region.length < 3 || area(region) < 1) {
      return;
    }

    const list = bySector.get(sectorOf[index]) ?? [];

    list.push(hull(region));
    bySector.set(sectorOf[index], list);
  });

  const result: [number, Point[]][] = [];

  for (const sector of [...bySector.keys()].sort((a, b) => a - b)) {
    const pieces = bySector.get(sector)!;
    let merge_available = true;

    while (merge_available) {
      merge_available = false;
      for (let i = 0; i < pieces.length && !merge_available; i++) {
        for (let j = i + 1; j < pieces.length && !merge_available; j++) {
          const union = hull([...pieces[i], ...pieces[j]]);
          const sum = area(pieces[i]) + area(pieces[j]);

          if (
            union.length <= 64 &&
            Math.abs(area(union) - sum) < 0.5 + sum * 1e-6
          ) {
            pieces[i] = union;
            pieces.splice(j, 1);
            merge_available = true;
          }
        }
      }
    }

    for (const piece of pieces) {
      result.push([sector, piece]);
    }
  }

  return result;
}
