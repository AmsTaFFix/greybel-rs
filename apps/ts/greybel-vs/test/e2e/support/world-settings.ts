import * as vscode from 'vscode';

const WORLD_SETTINGS = { 'world.idleTimeout': 5 };

before(async () => {
  for (const [key, value] of Object.entries(WORLD_SETTINGS)) {
    await vscode.workspace.getConfiguration('greybel').update(key, value, vscode.ConfigurationTarget.Workspace);
  }
});

after(async () => {
  for (const key of Object.keys(WORLD_SETTINGS)) {
    await vscode.workspace.getConfiguration('greybel').update(key, undefined, vscode.ConfigurationTarget.Workspace);
  }
});
