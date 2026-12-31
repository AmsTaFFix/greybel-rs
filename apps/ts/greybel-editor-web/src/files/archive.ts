import { strToU8, zipSync, type Zippable } from 'fflate';

export class Archive {
  readonly #files: Zippable = {};

  add(path: string, text: string): this {
    this.#files[path] = strToU8(text);

    return this;
  }

  get size(): number {
    return Object.keys(this.#files).length;
  }

  createBlob(): Blob {
    return new Blob([zipSync(this.#files, { level: 6 })], { type: 'application/zip' });
  }

  download(name: string): void {
    const url = URL.createObjectURL(this.createBlob());
    const link = document.createElement('a');

    link.href = url;
    link.download = name;
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 0);
  }
}
