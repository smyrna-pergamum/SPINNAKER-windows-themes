// Renders assets/icon.svg to the 1024 px PNG that `tauri icon` expects.
import { Resvg } from '@resvg/resvg-js';
import { readFileSync, writeFileSync } from 'node:fs';
const svg = readFileSync('assets/icon.svg', 'utf8');
for (const size of [1024, 256]) {
  const png = new Resvg(svg, { fitTo: { mode: 'width', value: size } }).render().asPng();
  writeFileSync(`assets/icon-${size}.png`, png);
}
console.log('icons rendered');
