import { Program } from './daemon.client.generated.js';

/** The protocol's `executable` tag, without the platform's executable suffix. */
export class ProgramName {
  static get(program: Program): string {
    const name = Program.members
      .find((member) => member.value === program)
      ?.tags.find((tag) => tag.name === 'executable')?.value;

    if (typeof name !== 'string') throw new Error(`the protocol names no executable for program ${program}`);

    return name;
  }
}
