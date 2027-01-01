import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { createGamepad } from '../src/gamepad.ts';
import { closesVersion, createKeyboardInput, INPUT_KEY_PRESS } from '../src/keyboard-input.ts';
import { BLACKOUT, ENDING, INPUT_ACTION, INTRO } from '../src/scene-input.ts';
import { initSync, PopWasm } from '../src/pkg/pop_wasm.js';

initSync({ module: readFileSync(new URL('../src/pkg/pop_wasm_bg.wasm', import.meta.url)) });

function device(index = 0) {
  return { id: 'Virtual pad', index, connected: true, axes: [0, 0], buttons: [{ pressed: false }, { pressed: false }] };
}

function setup(t, read) {
  const engine = new PopWasm();
  t.after(() => engine.free());
  const level = new Uint8Array(2304);
  level.fill(1, 0, 720);
  level[1953] = 2; // room 1 right to 2
  level[1956] = 1;
  level.set([1, 5, 255], 2112);
  level.fill(30, 2119, 2143);
  for (const n of [0, 1, 3]) engine.load_level(n, level);
  engine.select_level(3);
  const updates = [];
  const input = createGamepad(engine, s => updates.push(s), read);
  const tick = (keys = 0, focused = true) => {
    engine.set_input(input.sample(keys, focused));
    engine.tick();
  };
  return { engine, input, tick, status: () => updates.at(-1) };
}

test('WASM uses the centered pad for directions, with one independent switch per axis', t => {
  const pad = device(1);
  pad.axes = [0.15, -0.1];
  const { engine, input, tick, status } = setup(t, () => [null, pad]);
  assert.equal(status().joystick, true);
  assert.match(status().message, /40, 32/);
  for (let i = 0; i < 40; i++) tick(2); // Right held on the unselected keyboard
  assert.equal(engine.current_room(), 1);
  input.flipX();
  input.flipY();
  assert.ok(status().flipX && status().flipY);
  pad.axes = [-1, -0.1];
  for (let i = 0; i < 40 && engine.current_room() === 1; i++) tick(1);
  assert.equal(engine.current_room(), 2);
  input.center();
  assert.ok(!status().flipX && !status().flipY);
});

test('disconnected, replaced, invalid or inaccessible devices return control to the keyboard', t => {
  const pad = device();
  let pads = [pad];
  const { engine, input, tick, status } = setup(t, () => {
    if (!pads) throw new Error('Gamepad access denied');
    return pads;
  });
  for (const missing of [[null], [{ ...pad, id: 'unfamiliar' }], [{ ...pad, connected: false }],
    [{ ...pad, axes: [NaN, 0] }], [{ ...pad, axes: [0] }], undefined]) {
    pads = missing;
    tick();
    assert.equal(status().joystick, false);
    pads = [pad];
    tick();
    assert.equal(status().joystick, false);
    input.center();
    assert.equal(status().joystick, true);
  }
  pads = [];
  input.center();
  assert.match(status().message, /No gamepad/);
  for (let i = 0; i < 40 && engine.current_room() === 1; i++) tick(2);
  assert.equal(engine.current_room(), 2);
});

test('both pad buttons work with either device and blur neutralizes the entire pad', t => {
  const pad = device();
  const { engine, input, tick } = setup(t, () => [pad]);
  pad.axes = [1, 0];
  pad.buttons[0].pressed = true;
  assert.equal(input.sample(0, false), 0);
  for (let i = 0; i < 40; i++) tick(0, false);
  assert.equal(engine.current_room(), 1);
  assert.equal(input.sample(1), 1 | INPUT_ACTION);
  pad.buttons[0].pressed = false;
  engine.start_demo();
  tick();
  assert.equal(engine.current_level(), 0);
  input.keyboard();
  pad.buttons[1].pressed = true;
  tick();
  assert.equal(engine.current_level(), 1);
});

test('controller commands and version respect pause, demo, music and intro input rules', () => {
  const input = createKeyboardInput();
  for (const code of ['KeyJ', 'KeyK', 'KeyX', 'KeyY', 'KeyV']) {
    for (const [mode, paused, demo, title, song, runs, interrupts] of [
      [0, false, false, 0, false, true, false],
      [0, false, true, 0, false, true, true],
      [0, true, false, 0, false, false, true],
      [0, false, false, 0, true, false, true],
      [4, false, false, INTRO, false, false, true],
      [4, false, false, ENDING, false, false, false],
      [4, false, false, BLACKOUT, false, false, true],
      [3, false, false, 0, false, false, true],
    ]) {
      input.enterMode(mode, paused, demo, title, song);
      let called = false;
      input.shortcut(code, () => { called = true; });
      assert.equal(called, runs, code);
      assert.equal(input.sample(), interrupts ? INPUT_KEY_PRESS : 0, code);
      assert.equal(input.sample(), 0);
    }
  }
});

test('version waits for a fresh character, arrow or command, ignoring modifiers and repeat', () => {
  for (const [code, key] of [['ShiftLeft', 'Shift'], ['ControlRight', 'Control'], ['AltLeft', 'Alt']]) {
    assert.ok(!closesVersion({ code, key, repeat: false }));
  }
  for (const [code, key] of [['Space', ' '], ['KeyV', 'v'], ['Escape', 'Escape'], ['ArrowRight', 'ArrowRight']]) {
    assert.ok(!closesVersion({ code, key, repeat: true }));
    assert.ok(closesVersion({ code, key, repeat: false }));
  }
});
