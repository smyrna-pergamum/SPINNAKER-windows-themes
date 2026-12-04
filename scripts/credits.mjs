// Writes CREDITS.md from src/photos.json and src/themes.js.
import { readFileSync, writeFileSync } from 'node:fs';
const photos = JSON.parse(readFileSync('src/photos.json', 'utf8'));
const src = readFileSync('src/themes.js', 'utf8');
const names = Object.fromEntries([...src.matchAll(/T\('([a-z0-9]+)', '([^']+)'/g)].map((m) => [m[1], m[2]]));
let out = `# Credits

## Photos

Every theme ships with two photos from [Unsplash](https://unsplash.com), used under the
[Unsplash License](https://unsplash.com/license): free to use, with credit given here and inside the app.
SPINNAKER is free and not sold. All rights to the photos remain with their photographers.
Full-resolution originals are in [\`wallpapers/\`](wallpapers/); file names are \`<theme>-<n>.jpg\`.

| Theme | File | Photographer | Photo |
|---|---|---|---|
`;
for (const [id, list] of Object.entries(photos)) list.forEach((p, i) => {
  out += `| ${names[id] || id} | \`${id}-${i + 1}.jpg\` | ${p.authorUrl ? `[${p.author}](${p.authorUrl})` : p.author} | [${p.site}](${p.page}) |\n`;
});
out += `
If you are the photographer of one of these pictures and want it credited differently or removed,
please open an issue.

## Generated artwork

The "generated artwork" wallpapers are drawn in code by SPINNAKER (\`src/wallgen.js\`) and are MIT licensed like the rest of the project.

## Icons

[Lucide](https://lucide.dev) — ISC License.

## Fonts

All fonts come from Google Fonts through [Fontsource](https://fontsource.org) and are licensed under the
SIL Open Font License 1.1: Inter, Space Grotesk, JetBrains Mono, Playfair Display, Press Start 2P, Orbitron,
Bebas Neue, Archivo Black, Fraunces, DM Serif Display, Caveat, Comic Neue, Cinzel, Syne, Unbounded, VT323,
Rajdhani, Cormorant Garamond, Nunito, Permanent Marker, Bangers, Silkscreen, Monoton, Major Mono Display,
Outfit, Righteous, Shrikhand, DM Sans, IBM Plex Mono, Manrope.

## Data

Weather: [Open-Meteo](https://open-meteo.com) (CC BY 4.0).
`;
writeFileSync('CREDITS.md', out);
console.log('CREDITS.md written');
