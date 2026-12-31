import { readFileSync } from 'node:fs';

import { inject } from 'vitest';

const COMMANDS = JSON.parse(
  readFileSync(`${inject('rust')}/greybel-terminal-extension/tests/fixtures/commands.json`, 'utf8')
) as {
  batches: { name: string; line: string }[];
};

function getBatchLine(name: string): string {
  const batch = COMMANDS.batches.find((candidate) => candidate.name === name);

  if (!batch) throw new Error(`Unknown terminal command fixture: ${name}`);

  return batch.line;
}

export const CASE_INDICES = [0, 24, 25, 29];

export const MEAN = 0.2;
export const OVER_LIMIT = 0.002;

export const SCENE_COMMANDS = getBatchLine('a red and a green pixel at 1.5 UI pixels each');
export const LARGE_SCENE_COMMANDS = SCENE_COMMANDS.replace(',1.5,', ',16,');
// 40 × 20 scene pixels at 15 UI pixels each on the green background: 603 × 304 UI pixels with its position, as a game
// program lays out a scene for a maximized terminal.
export const GAME_SCENE_COMMANDS = SCENE_COMMANDS.replace(',2,1,1.5,255,', ',40,20,15,16711935,');
// The same scene at 5 UI pixels per scene pixel, as the program lays it out for a smaller terminal.
export const SMALLER_SCENE_AREA = '\u001b]gb;0,0,0,2|25,3,4,40,20,5,27|\u0007';
export const DOCK_AT_BOTTOM = getBatchLine('dock at the bottom');
// The fixture changes only the placement version.
export const TINT_AND_SHOW = getBatchLine('a white tint and a show');
