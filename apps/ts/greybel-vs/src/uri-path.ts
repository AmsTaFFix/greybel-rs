import { Uri } from 'vscode';

export class UriPath {
  static get(uri: Uri): string {
    return Uri.parse(uri.toString()).path;
  }
}
