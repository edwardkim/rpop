// Verify the directory uploaded by Actions, including the compiled WASM itself.
import assert from 'node:assert/strict';
import { lstatSync, readFileSync, readdirSync } from 'node:fs';
import { initSync, PopWasm } from '../web/src/pkg/pop_wasm.js';

const site = new URL('../web/dist-pages/', import.meta.url);
const read = path => readFileSync(new URL(path, site));
const allowed = new Set(['index.html', 'assets/manifest.json', 'assets/screens/PAC.PROOM']);
const manifest = JSON.parse(read('assets/manifest.json'));
const images = [
  'IMG.BGTAB1.DUN', 'IMG.BGTAB1.PAL', 'IMG.BGTAB2.DUN', 'IMG.BGTAB2.PAL',
  'IMG.CHTAB1', 'IMG.CHTAB2', 'IMG.CHTAB3', 'IMG.CHTAB4.FAT', 'IMG.CHTAB4.GD',
  'IMG.CHTAB4.SHAD', 'IMG.CHTAB4.SKEL', 'IMG.CHTAB4.VIZ', 'IMG.CHTAB5',
  'IMG.CHTAB6.A', 'IMG.CHTAB6.B', 'IMG.CHTAB7',
];
const levels = Array.from({ length: 15 }, (_, n) => `LEVEL${n}`);
const title = ['title.png', 'title.json'];
const audio = ['music.ogg', 'music.json', 'sounds.ogg', 'sounds.json'];
const compatible = ['music.mp3', 'sounds.mp3'];
assert.deepEqual(manifest, {
  images, levels: [...levels].sort(), screens: ['PAC.PROOM'], title, audio: [...audio, ...compatible],
});
for (const name of compatible) allowed.add(`assets/audio/${name}`);
for (const [folder, source, files] of [['title', 'gfx', title], ['audio', 'audio', audio]]) {
  for (const name of files) {
    const path = `assets/${folder}/${name}`;
    const original = new URL(`../third_party/princejs/${source}/${name}`, import.meta.url);
    assert.ok(read(path).equals(readFileSync(original)), `Pages asset mismatch: ${name}`);
    allowed.add(path);
  }
}
const { frames } = JSON.parse(read('assets/title/title.json'));
for (const frame of ['main_background', 'presents', 'author', 'prince', 'in_the_absence',
  'marry_jaffar', 'credits', 'the_tyrant']) {
  assert.ok(frames[frame]?.frame.w > 0 && frames[frame].frame.h > 0, frame);
}
for (const [file, count] of [['music', 22], ['sounds', 33]]) {
  const { spritemap, resources } = JSON.parse(read(`assets/audio/${file}.json`));
  assert.deepEqual(resources, [`${file}.ogg`]);
  assert.equal(Object.keys(spritemap).length, count);
  assert.ok(Object.values(spritemap).every(({ start, end }) => start >= 0 && end > start));
}
for (const file of images) allowed.add(`assets/images/${file}`);
for (const file of levels) allowed.add(`assets/levels/${file}`);
for (const file of ['index.html', 'classroom.css', 'classroom.js', 'rules.js', 'art.js', 'worksheet.html']) {
  allowed.add(`learn/${file}`);
}

const html = read('index.html').toString();
assert.ok(html.includes('href="./learn/index.html"'));
const assets = readdirSync(new URL('assets/', site));
function bundle(pattern) {
  const matches = assets.filter(file => pattern.test(file));
  assert.equal(matches.length, 1, `Expected one file for ${pattern}`);
  allowed.add(`assets/${matches[0]}`);
  return matches[0];
}
const js = bundle(/^index-[\w-]+\.js$/);
const css = bundle(/^index-[\w-]+\.css$/);
const wasm = bundle(/^pop_wasm_bg-[\w-]+\.wasm$/);
assert.ok(html.includes(`src="./assets/${js}"`) && html.includes(`href="./assets/${css}"`));
assert.ok(read(`assets/${js}`).includes(wasm));

// upload-pages-artifact follows symlinks. Reject them and any extra files.
for (const path of readdirSync(site, { recursive: true })) {
  const stat = lstatSync(new URL(path, site));
  if (stat.isDirectory()) continue;
  assert.ok(stat.isFile() && stat.nlink === 1 && stat.size && allowed.delete(path),
    `Unexpected, linked or empty Pages file: ${path}`);
}
assert.equal(allowed.size, 0, `Missing Pages files: ${[...allowed]}`);

const { memory } = initSync({ module: read(`assets/${wasm}`) });
const game = new PopWasm();
try {
  for (const name of images) assert.ok(game.load_image_table(name, read(`assets/images/${name}`)) > 0);
  for (const [n, name] of levels.entries()) game.load_level(n, read(`assets/levels/${name}`));
  const room = read('assets/screens/PAC.PROOM');
  assert.equal(room.length, 40 * 192);
  game.load_packed_screen('PAC.PROOM', room);
  game.start_attract_mode();
  assert.equal(game.view_mode(), 4);
  assert.equal(game.title_sequence(), 1);
  assert.equal(game.title_uses_framebuffer(), false);
  assert.ok(game.take_audio_events().includes(38), 'Missing opening audio event');
  game.new_game();
  assert.equal(game.current_level(), 1);
  assert.equal(game.view_mode(), 0);
  const frame = () => new Uint8Array(memory.buffer, game.framebuffer_ptr(), game.framebuffer_len()).slice();
  const first = frame();
  assert.equal(first.length, 560 * 192 * 4);
  assert.ok(first.some((value, i) => i % 4 !== 3 && value > 64), 'Empty first frame');
  game.set_input(1);
  for (let i = 0; i < 16; i++) game.tick();
  const frameAfter = frame();
  assert.ok(first.some((value, i) => value !== frameAfter[i]), 'Game did not advance');
  console.log('Pages WASM smoke test passed:', game.debug_info());
} finally {
  game.free();
}
