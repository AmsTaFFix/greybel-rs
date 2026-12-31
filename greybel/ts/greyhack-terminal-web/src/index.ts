export type { WasmSource } from 'wasm-host/worker';
export { openTerminal } from './open-terminal.js';
export {
  ScenePlacement,
  Region,
  Color,
  DistanceField,
  Frame,
  LineLimits,
  Material,
  Mesh,
  Scene,
  TerminalSize,
  Vector2,
  Vector4,
  type Atlas,
  type Image,
  type TextureSet
} from './terminal.client.generated.js';
export { RenderError } from './webgl/render-error.js';
export { TerminalPage } from './terminal-page.js';
export type { TextureImage } from './webgl/texture.js';
export { WebGlRenderer } from './webgl/renderer.js';
