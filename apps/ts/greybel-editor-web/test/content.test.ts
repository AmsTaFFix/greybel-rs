import { describe, expect, it } from 'vitest';

import { ProjectContent } from '../src/project/content.js';

describe('the text of a project', () => {
  it("should be the code of greybel-js's single file", () => {
    const singleFileProject = new ProjectContent('main.src', new Map([['main.src', 'print(1)']]));

    expect(singleFileProject.encode()).toBe('print(1)');
    expect(ProjectContent.decode('print(1)')).toEqual(singleFileProject);
  });

  it('should be a project document for several files', () => {
    const project = new ProjectContent(
      'lib/a.src',
      new Map([
        ['lib/a.src', 'import_code("/b.src")'],
        ['b.src', 'print(2)']
      ])
    );

    expect(ProjectContent.decode(project.encode())).toEqual(project);
  });

  it('should be code when it is JSON but no project document', () => {
    for (const text of ['{"a": 1}', '{"greybel":"project","version":2,"entry":"a","files":{"a":""}}', '{']) {
      expect(ProjectContent.decode(text).files.get('main.src')).toBe(text);
    }
  });

  it('should be code when a path of the document is invalid', () => {
    const text = JSON.stringify({ greybel: 'project', version: 1, entry: 'a', files: { '../a': '' } });

    expect(ProjectContent.decode(text).files.get('main.src')).toBe(text);
  });
});
