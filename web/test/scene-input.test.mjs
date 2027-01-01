import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { initSync, PopWasm } from '../src/pkg/pop_wasm.js';
import { createGameTick } from '../src/game-tick.ts';
import { createKeyboardInput } from '../src/keyboard-input.ts';
import { createSceneInput, INPUT_ACTION } from '../src/scene-input.ts';

initSync({ module: readFileSync(new URL('../src/pkg/pop_wasm_bg.wasm', import.meta.url)) });

test('a fatal fall in WASM waits for its own cue, then offers a retry and returns to the title', t => {
  const engine = new PopWasm();
  t.after(() => engine.free());
  const level = new Uint8Array(2304);
  level.set([1, 25], 2112); // bottom row over a pit with no room below
  level.fill(30, 2119, 2143);
  engine.load_level(3, level);
  engine.select_level(3);
  let playing = false;
  const flashes = [];
  let stillTick = 1;
  const tick = createGameTick(engine, {
    playEvents(events) {
      if (events.includes(23)) flashes.push(stillTick);
      if (events.includes(17)) {
        playing = true;
        return { id: 17 };
      }
    },
    isPlaying: () => playing,
    stopMusic() { playing = false; },
  }, createSceneInput(engine, () => {}));

  for (let i = 0; i < 30 && !playing; i++) tick(0);
  assert.ok(playing);
  for (let i = 0; i < 32; i++) tick(INPUT_ACTION);
  assert.equal(engine.music_wait_cue(), 17);
  assert.equal(engine.continue_visible(), false);
  playing = false;
  for (stillTick = 2; stillTick <= 259; stillTick++) {
    tick(0);
    if (stillTick <= 5) assert.equal(engine.continue_visible(), stillTick === 5);
    assert.equal(engine.view_mode(), stillTick === 259 ? 4 : 0);
  }
  assert.deepEqual(flashes, [169, 177, 185, 193, 201, 209, 217, 225, 233, 241]);
});

test('WASM converts a legacy save once and retains the new announcement offset', t => {
  const { engine } = setup(t);
  const save = engine.export_save_state();
  assert.equal(save, 'v2,3,5,30426,18');
  assert.equal(engine.import_save_state(save), true);
  assert.equal(engine.export_save_state(), save);
  assert.equal(engine.import_save_state('v2,3,5,30426,19'), false);
  assert.equal(engine.export_save_state(), save);
});

test('level 13 WASM holds the game clock only while the dispatched entrance cue plays', t => {
  const engine = new PopWasm();
  t.after(() => engine.free());
  const level = new Uint8Array(2304);
  level.fill(1, 0, 720);
  level[1961] = 1; // room 3 right to room 1
  level[1952] = 3;
  level.set([3, 7, 255], 2112); // running right
  level.fill(30, 2119, 2143);
  level[2119] = 7; // boss on the top row in room 1
  level[2143] = 255;
  level[4] = 19; // torch
  engine.load_level(13, level);
  assert.ok(engine.import_save_state('13,3,12984,0'));

  let playing = false;
  let starts = 0;
  const tick = createGameTick(engine, {
    playEvents(events) {
      if (events.includes(35)) {
        starts++;
        playing = true;
        return { id: 35 };
      }
    },
    isPlaying: () => playing,
    stopMusic() { playing = false; },
  }, createSceneInput(engine, () => {}));

  for (let i = 0; i < 35 && !playing; i++) tick(engine.current_room() === 3 ? 2 : 0);
  assert.equal(starts, 1);
  assert.equal(engine.current_room(), 1);
  const time = engine.remaining_seconds();
  for (let i = 0; i < 24; i++) tick(0);
  assert.equal(engine.remaining_seconds(), time);
  playing = false;
  for (let i = 0; i < 12; i++) tick(0);
  assert.equal(engine.remaining_seconds(), time - 1);
  assert.equal(starts, 1);
});

function setup(t) {
  const engine = new PopWasm();
  t.after(() => engine.free());
  // Synthetic blueprint with a walkable row and open exit in room 2.
  const level = new Uint8Array(2304);
  level.fill(1, 40, 50);
  level[40] = 16; // exit
  level[720 + 40] = 172; // fully open
  level[2112] = 1; // starting room
  level[2113] = 15; // starting tile
  level.fill(30, 2119, 2143); // no guards
  engine.load_level(3, level);
  engine.load_level(4, level);
  assert.equal(engine.import_save_state('3,5,12984,0'), true);
  return { engine, input: createSceneInput(engine, () => {}) };
}

test('the last stair frame in WASM holds level 3 until the recording ends, then starts Cut 2', t => {
  const { engine, input } = setup(t);
  engine.select_room(2);
  let playing = false;
  const tick = createGameTick(engine, {
    playEvents(events, cue) {
      if (events.includes(26)) {
        assert.equal(cue, 26);
        playing = true;
        return { id: 26 };
      }
    },
    isPlaying: () => playing,
    stopMusic() { playing = false; },
  }, input);
  tick(4); // Up on the open exit
  for (let i = 0; i < 64 && !playing; i++) tick(0);
  assert.ok(playing);
  const save = engine.export_save_state();
  assert.match(save, /^v2,3,5,/);
  for (let i = 0; i < 40; i++) tick(INPUT_ACTION);
  assert.equal(engine.view_mode(), 0);
  assert.equal(engine.music_wait_cue(), 26);
  assert.equal(engine.export_save_state(), save);
  playing = false;
  tick(0);
  assert.equal(engine.view_mode(), 3);
  assert.equal(engine.current_cutscene(), 2);
  assert.equal(engine.export_save_state(), save.replace('v2,3,', 'v2,4,'));
});

function enter(input, repeat = false) {
  const event = new Event('keydown', { cancelable: true });
  Object.assign(event, { code: 'Enter', repeat });
  input.keyDown(event);
  return event.defaultPrevented;
}

function playKeys(t, demo) {
  const engine = new PopWasm();
  t.after(() => engine.free());
  const level = new Uint8Array(2304);
  level.fill(1, 0, 720);
  level.set([1, 5], 2112);
  level.fill(30, 2119, 2143);
  for (const number of [0, 1, 3]) engine.load_level(number, level);
  if (demo) engine.start_demo();
  else engine.select_level(3);
  const keyboard = createKeyboardInput();
  const input = createSceneInput(engine, () => assert.fail('not an intro or cutscene'));
  const sync = () => keyboard.enterMode(engine.view_mode(), engine.paused(), engine.current_level() === 0);
  sync();
  const tick = (code, key) => {
    if (code) {
      const event = { code, key, repeat: false };
      if (!input.keyDown(event)) keyboard.keyDown(event);
      keyboard.keyUp(code);
    }
    input.tick(keyboard.sample());
    sync();
  };
  return { engine, keyboard, tick };
}

test('WASM advances exactly one frame for each fresh Escape after pause and consumes resume', t => {
  const { engine, tick } = playKeys(t, false);
  const elapsed = () => Number(engine.export_save_state().split(',')[3]);
  tick('Escape');
  assert.ok(engine.paused());
  assert.equal(elapsed(), 0);
  tick('Escape');
  tick('Escape');
  tick();
  assert.equal(elapsed(), 2);
  assert.ok(engine.paused());
  tick('KeyR');
  assert.equal(engine.paused(), false);
  assert.equal(elapsed(), 3);
  tick('Escape');
  tick('KeyQ', 'q');
  assert.equal(engine.paused(), false);
  assert.equal(elapsed(), 4);
});

test('WASM keeps the demo on resume, then starts a fresh game on a separate tap', t => {
  const { engine, keyboard, tick } = playKeys(t, true);
  for (const [code, key] of [['Enter'], ['Space'], ['KeyR'], ['KeyQ', 'q'], ['KeyZ']]) {
    engine.start_demo();
    keyboard.enterMode(0, false, true);
    tick('Escape');
    tick('Escape');
    assert.ok(engine.paused());
    tick(code, key);
    assert.equal(engine.paused(), false);
    assert.equal(engine.current_level(), 0);
    tick(code, key);
    assert.equal(engine.current_level(), 1);
    assert.equal(engine.remaining_seconds(), 3600);
  }
});

test('Ctrl+S can wake a paused WASM demo or toggle effects, Ctrl+N also ends it', t => {
  const { engine, keyboard, tick } = playKeys(t, true);
  const calls = [];
  tick('Escape');
  for (const code of ['KeyS', 'KeyS', 'KeyN']) {
    keyboard.shortcut(code, () => calls.push(code));
    tick();
    assert.equal(engine.paused(), false);
    assert.equal(engine.current_level(), code === 'KeyN' ? 1 : 0);
  }
  assert.deepEqual(calls, ['KeyS', 'KeyN']);
});

for (const [name, activate] of [['Enter', enter], ['canvas click', input => input.click()]]) {
  test(`${name} skips a cutscene without resetting the level, strength or clock`, t => {
    const { engine, input } = setup(t);
    engine.select_room(2);
    // A tap between ticks on the stairs triggers a real intermission.
    const keyboard = createKeyboardInput();
    keyboard.enterMode(engine.view_mode());
    keyboard.keyDown({ code: 'ArrowUp', repeat: false });
    keyboard.keyUp('ArrowUp');
    input.tick(keyboard.sample());
    for (let i = 0; i < 64 && engine.view_mode() === 0; i++) input.tick(0);
    assert.equal(engine.view_mode(), 3);
    assert.equal(engine.current_cutscene(), 2);
    const save = engine.export_save_state();
    assert.match(save, /^v2,4,5,/);
    assert.equal(activate(input), true);
    input.tick(0);
    assert.equal(engine.view_mode(), 0);
    assert.equal(engine.current_level(), 4);
    assert.equal(engine.export_save_state(), save);
  });

  test(`${name} still starts a new game from the intro`, t => {
    const { engine, input } = setup(t);
    engine.start_attract_mode();
    activate(input);
    input.tick(0);
    assert.equal(engine.view_mode(), 0);
    assert.equal(engine.current_level(), 1);
  });
}

test('held Shift does not swallow a click, and repeated Enter cannot skip another cutscene', t => {
  const { engine, input } = setup(t);
  input.tick(INPUT_ACTION);
  engine.select_cutscene(2);
  input.click();
  enter(input);
  input.tick(INPUT_ACTION);
  input.tick(INPUT_ACTION);
  assert.equal(engine.view_mode(), 0);
  assert.equal(engine.current_level(), 3);
  engine.select_cutscene(3);
  enter(input, true);
  input.tick(0);
  input.tick(0);
  assert.equal(engine.view_mode(), 3);
});

test('one action pulse preserves held keys and is discarded on blur or mode change', () => {
  const masks = [];
  let mode = 3;
  const input = createSceneInput({
    view_mode: () => mode,
    paused: () => false,
    set_input: mask => masks.push(mask),
    tick() {},
  }, () => {});
  const right = 1 << 1;
  input.click();
  input.tick(right);
  input.tick(right);
  enter(input);
  input.cancel();
  input.tick(0);
  input.click();
  mode = 0;
  input.tick(0);
  assert.equal(input.click(), false);
  assert.equal(enter(input), false);
  assert.deepEqual(masks, [right | INPUT_ACTION, right, 0, 0]);
});
