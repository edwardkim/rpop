import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { initSync, PopWasm } from '../src/pkg/pop_wasm.js';
import { createGameTick } from '../src/game-tick.ts';
import { createKeyboardInput, INPUT_RESTART } from '../src/keyboard-input.ts';
import { createSceneInput, INPUT_ACTION } from '../src/scene-input.ts';

initSync({ module: readFileSync(new URL('../src/pkg/pop_wasm_bg.wasm', import.meta.url)) });

function setup(t) {
  const engine = new PopWasm();
  t.after(() => engine.free());
  const level = new Uint8Array(2304);
  level.fill(1, 0, 720);
  level.fill(30, 2119, 2143);
  for (const n of [0, 1, 14]) {
    level.set([n === 14 ? 5 : 1, 5], 2112);
    engine.load_level(n, level);
  }
  const keyboard = createKeyboardInput();
  const sync = () => keyboard.enterMode(engine.view_mode(), engine.paused(), false, engine.title_sequence());
  const starts = [];
  let active;
  const stop = () => { active = undefined; };
  const scene = createSceneInput(engine, stop);
  const tick = createGameTick(engine, {
    isPlaying: playback => playback === active,
    stopMusic: stop,
    playEvents(events) {
      for (const id of events) {
        if (id === 44 || id === 55) {
          starts.push(id);
          active = { id };
          return active;
        }
      }
    },
  }, scene);
  const tap = code => {
    const event = { code, repeat: false, preventDefault() {} };
    if (!scene.keyDown(event)) keyboard.keyDown(event);
    keyboard.keyUp(code);
    tick(keyboard.sample());
    sync();
  };
  return { engine, scene, keyboard, tick, starts, stop, sync, tap };
}

test('WASM waits for both victory cues and then a new keyboard event, even with a held button', t => {
  const { engine, scene, keyboard, tick, starts, stop, sync, tap } = setup(t);
  engine.select_level(14);
  tick(0);
  assert.equal(engine.current_cutscene(), 7);
  tap('Enter');
  assert.equal(engine.title_screen(), 8);
  assert.equal(engine.title_sequence(), 2);
  assert.deepEqual(starts, [44]);
  assert.equal(scene.click(), false);
  keyboard.shortcut('KeyL', () => assert.fail('no load during ending'));
  tap('Enter');
  for (let i = 0; i < 200; i++) tick(INPUT_RESTART);
  assert.equal(engine.title_screen(), 8);
  stop();
  for (let i = 0; i < 5; i++) tick(0);
  assert.equal(engine.title_screen(), 9);
  for (let i = 0; i < 23; i++) tick(0);
  assert.equal(engine.title_screen(), 10);
  assert.deepEqual(starts, [44, 55]);
  for (let i = 0; i < 30; i++) tick(INPUT_ACTION);
  assert.equal(engine.title_screen(), 10);
  stop();
  for (let i = 0; i < 18; i++) tick(INPUT_ACTION);
  assert.equal(engine.title_screen(), 11);
  assert.equal(engine.title_uses_framebuffer(), true);
  assert.equal(engine.title_sequence(), 3);
  sync();
  assert.equal(scene.click(), false);
  tick(0);
  tick(INPUT_ACTION);
  assert.equal(engine.title_screen(), 11);
  tap('Enter');
  assert.equal(engine.title_sequence(), 1);
  assert.equal(engine.title_screen(), 0);
  tick(0);
  assert.equal(engine.view_mode(), 4);
  tap('KeyQ');
  assert.equal(engine.current_level(), 1);
  assert.equal(engine.view_mode(), 0);
});

test('intro Escape pauses and Enter starts play, while arrows still browse manual previews', t => {
  const { engine, sync, tap, tick } = setup(t);
  engine.start_attract_mode();
  sync();
  tap('Escape');
  assert.ok(engine.paused());
  for (let i = 0; i < 40; i++) tick(0);
  assert.equal(engine.title_screen(), 0);
  tap('Enter');
  assert.equal(engine.view_mode(), 0);
  assert.equal(engine.paused(), false);
  engine.select_title_screen(6);
  assert.equal(engine.title_sequence(), 0);
  tick(2);
  assert.equal(engine.title_screen(), 7);
});

test('WASM prefers a valid packed card and reverts to the preview on a malformed replacement', t => {
  const { engine } = setup(t);
  const splash = [0];
  for (let col = 0; col < 80; col++) splash.push(0x82, 96, 0x83, 96);
  engine.load_packed_screen('PAC.SPLASH', Uint8Array.from(splash));
  engine.select_title_screen(0);
  assert.equal(engine.title_uses_framebuffer(), true);
  engine.select_title_screen(3);
  assert.equal(engine.title_uses_framebuffer(), false);
  engine.load_packed_screen('DEL.TITLE', Uint8Array.of(1, 0xff));
  assert.equal(engine.title_uses_framebuffer(), true);
  engine.load_packed_screen('DEL.TITLE', Uint8Array.of(1));
  assert.equal(engine.title_uses_framebuffer(), false);
});
