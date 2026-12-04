// Downloads every theme photo listed in src/photos.json from Unsplash in three
// sizes: full (up to 7680 px, kept in the repo for 4K/5K/8K screens),
// 2560 px (shipped inside the installer) and 640 px thumbnails (UI).
// Usage: node scripts/fetch-wallpapers.mjs [--force]
import { mkdirSync, existsSync, writeFileSync, readFileSync, statSync } from 'node:fs';
const photos = JSON.parse(readFileSync('src/photos.json', 'utf8'));
const force = process.argv.includes('--force');
const sizes = [
  { dir: 'wallpapers', w: 7680, q: 82 },
  { dir: 'src-tauri/resources/wallpapers', w: 2560, q: 82 },
  { dir: 'public/thumbs', w: 640, q: 72 },
];
for (const s of sizes) mkdirSync(s.dir, { recursive: true });
const jobs = [];
for (const [id, list] of Object.entries(photos)) list.forEach((p, i) => sizes.forEach((s) => jobs.push({ id, i, p, s })));
let done = 0, failed = 0;
async function run(j) {
  const file = `${j.s.dir}/${j.id}-${j.i + 1}.jpg`;
  if (!force && existsSync(file) && statSync(file).size > 1000) return;
  const url = `${j.p.url}?w=${j.s.w}&q=${j.s.q}&fm=jpg&fit=max`;
  for (let attempt = 0; attempt < 3; attempt++) {
    try {
      const r = await fetch(url, { headers: { 'User-Agent': 'SPINNAKER-build' } });
      if (!r.ok) throw new Error(r.status);
      writeFileSync(file, Buffer.from(await r.arrayBuffer()));
      return;
    } catch (e) { if (attempt === 2) { failed++; console.error('FAIL', file, e.message); } }
  }
}
const pool = 6;
let next = 0;
await Promise.all(Array.from({ length: pool }, async () => {
  while (next < jobs.length) { const j = jobs[next++]; await run(j); if (++done % 30 === 0) console.log(done, '/', jobs.length); }
}));
console.log('done', done, 'failed', failed);
