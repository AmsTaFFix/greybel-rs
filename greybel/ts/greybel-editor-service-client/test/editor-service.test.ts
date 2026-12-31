import { afterEach, describe, expect, it, vi } from 'vitest';

import { EditorService, EditorServiceError, ProjectDocumentText, Workspace } from '../src/index.js';

describe('EditorService', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('should post a workspace and read the stored one', async () => {
    const fetch = vi.fn(
      () =>
        new Response('{"entry":"main.src","files":{"main.src":"print 1"},"id":"a","createdAt":"2026-11-23T10:00:00Z"}')
    );

    vi.stubGlobal('fetch', fetch);

    const savedWorkspace = await new EditorService('https://service').saveWorkspace(
      new Workspace({ entry: 'main.src', files: { 'main.src': 'print 1' } })
    );

    expect([savedWorkspace.id, savedWorkspace.entry, savedWorkspace.createdAt]).toEqual([
      'a',
      'main.src',
      '2026-11-23T10:00:00Z'
    ]);
    expect(fetch).toHaveBeenCalledWith('https://service/workspaces', {
      method: 'POST',
      body: '{"entry":"main.src","files":{"main.src":"print 1"}}',
      headers: { 'Content-Type': 'application/json' }
    });
  });

  it("should report the service's message and reject a workspace with an invalid path", async () => {
    vi.stubGlobal('fetch', () => Promise.resolve(new Response('{"message":"Too many saves"}', { status: 429 })));

    await expect(new EditorService('https://service').findWorkspace('a')).rejects.toThrow(
      new EditorServiceError('Too many saves')
    );

    vi.stubGlobal('fetch', () =>
      Promise.resolve(new Response('{"entry":"a","files":{"../a":""},"id":"a","createdAt":"t"}'))
    );

    await expect(new EditorService('https://service').findWorkspace('a')).rejects.toThrow(/isn't a workspace/);
  });
});

describe('ProjectDocumentText', () => {
  it('should read back the document it writes and nothing else', () => {
    const text = ProjectDocumentText.write('a.src', { 'a.src': 'print 1', 'lib/b.src': 'x = 1' });

    expect(ProjectDocumentText.read(text)?.files).toEqual({ 'a.src': 'print 1', 'lib/b.src': 'x = 1' });
    expect(ProjectDocumentText.read('print 1')).toBeUndefined();
    expect(ProjectDocumentText.read('{"greybel":"other","version":1,"entry":"a","files":{"a":""}}')).toBeUndefined();
    expect(
      ProjectDocumentText.read('{"greybel":"project","version":1,"entry":"a","files":{"./a":""}}')
    ).toBeUndefined();
  });
});
