// Build Web Audio alternatives only from the two staged local recordings.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const assets = new URL('../web/dist-pages/assets/', import.meta.url);
const manifestPath = new URL('manifest.json', assets);
const manifest = JSON.parse(readFileSync(manifestPath));
const cwd = fileURLToPath(new URL('audio/', assets));
const ffmpeg = process.env.FFMPEG || 'ffmpeg';
const run = args => execFileSync(ffmpeg, ['-nostdin', '-v', 'error', '-xerror', ...args],
  { cwd, stdio: 'inherit' });

for (const name of ['music', 'sounds']) {
  const output = `${name}.mp3`;
  // Keep the full duration and the original JSON cue positions.
  run(['-y', '-i', `${name}.ogg`, '-map', '0:a:0', '-map_metadata', '-1',
    '-c:a', 'libmp3lame', '-b:a', '128k', '-write_xing', '1', output]);
  run(['-i', output, '-f', 'null', '-']);
  if (!manifest.audio.includes(output)) manifest.audio.push(output);
}
writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + '\n');
