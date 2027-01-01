import assert from 'node:assert/strict';
import test from 'node:test';
import {
  createKeyboardInput, INPUT_KEY_PRESS, INPUT_PAUSE, INPUT_RESTART, INPUT_SHOW_TIME,
} from '../src/keyboard-input.ts';
import { INPUT_ACTION } from '../src/scene-input.ts';

const LEFT = 1, RIGHT = 2, UP = 4, DOWN = 8;

function setup() {
  const input = createKeyboardInput();
  input.enterMode(0);
  const press = code => input.keyDown({ code, repeat: false });
  const tap = code => {
    press(code);
    input.keyUp(code);
  };
  return { input, press, tap };
}

test('only the last short direction reaches the next play tick, including diagonals', () => {
  const { input, tap } = setup();
  tap('ArrowLeft');
  tap('KeyO');
  assert.equal(input.sample(), UP | RIGHT);
  assert.equal(input.sample(), 0);
  tap('KeyK');
  assert.equal(input.sample(), DOWN);
  assert.equal(input.sample(), 0);
});

test('a gameplay song consumes commands, retaining held directions when the recording ends', () => {
  const { input, press, tap } = setup();
  input.enterMode(0, false, false, 0, true);
  const ran = [];
  for (const key of ['KeyR', 'KeyA', 'KeyG', 'KeyL', 'KeyS', 'KeyN']) {
    input.shortcut(key, () => ran.push(key));
  }
  assert.deepEqual(ran, ['KeyS', 'KeyN']);
  assert.equal(input.sample(), INPUT_KEY_PRESS);
  press('ArrowLeft');
  tap('KeyR');
  input.enterMode(0);
  assert.equal(input.sample(), LEFT);
  tap('Escape');
  assert.equal(input.sample(), LEFT | INPUT_PAUSE | INPUT_KEY_PRESS);
});

test('a quick turn or jump while running preserves the held direction on later ticks', () => {
  const { input, press, tap } = setup();
  press('KeyD');
  assert.equal(input.sample(), RIGHT);
  tap('ArrowLeft');
  assert.equal(input.sample(), LEFT);
  assert.equal(input.sample(), RIGHT);
  tap('KeyI');
  assert.equal(input.sample(), UP | RIGHT);
  assert.equal(input.sample(), RIGHT);
});

test('releasing one key preserves aliases, diagonal components and held action', () => {
  const { input, press } = setup();
  for (const [a, b, both, remaining] of [
    ['KeyU', 'ArrowLeft', UP | LEFT, LEFT],
    ['ArrowLeft', 'KeyU', UP | LEFT, UP | LEFT],
    ['ShiftLeft', 'KeyZ', INPUT_ACTION, INPUT_ACTION],
    ['KeyZ', 'ShiftRight', INPUT_ACTION, INPUT_ACTION],
  ]) {
    press(a);
    press(b);
    assert.equal(input.sample(), both);
    input.keyUp(a);
    assert.equal(input.sample(), remaining);
    input.keyUp(b);
    assert.equal(input.sample(), 0);
  }
});

test('normal play samples held action, restart and time, and shortcut keyup is harmless', () => {
  const { input, press, tap } = setup();
  for (const code of ['ShiftLeft', 'ShiftRight', 'KeyZ', 'KeyR', 'Space']) tap(code);
  assert.equal(input.sample(), 0);
  assert.equal(press('Enter'), 0);
  press('ArrowLeft');
  input.keyUp('KeyA'); // Ctrl+A was handled before keyboard input.
  assert.equal(input.sample(), LEFT);
});

test('Escape is a fresh event even across consecutive ticks, never on auto-repeat', () => {
  const { input, tap, press } = setup();
  tap('Escape');
  assert.equal(input.sample(), INPUT_PAUSE | INPUT_KEY_PRESS);
  input.enterMode(0, true);
  press('Escape');
  assert.equal(input.sample(), INPUT_PAUSE | INPUT_KEY_PRESS);
  input.keyDown({ code: 'Escape', repeat: true });
  assert.equal(input.sample(), 0);
  input.keyUp('Escape');
  tap('Escape');
  assert.equal(input.sample(), INPUT_PAUSE | INPUT_KEY_PRESS);
});

test('a pause or demo captures ordinary keys, aliases and brief commands but samples Shift separately', () => {
  const { input, tap, press } = setup();
  for (const paused of [false, true]) {
    input.enterMode(0, paused, !paused);
    for (const code of ['Enter', 'KeyZ', 'Backspace', 'Tab']) {
      tap(code);
      assert.equal(input.sample(), INPUT_KEY_PRESS);
    }
    input.keyDown({ code: 'KeyQ', key: 'q', repeat: false });
    input.keyUp('KeyQ');
    assert.equal(input.sample(), INPUT_KEY_PRESS);
    for (const code of ['ShiftLeft', 'ControlLeft', 'AltRight', 'F10']) tap(code);
    assert.equal(input.sample(), 0);
    press('ShiftRight');
    tap('Space');
    assert.equal(input.sample(), INPUT_ACTION | INPUT_KEY_PRESS | INPUT_SHOW_TIME);
    input.keyUp('ShiftRight');
    tap('KeyR');
    assert.equal(input.sample(), INPUT_KEY_PRESS | INPUT_RESTART);
    press('KeyD');
    assert.equal(input.sample(), INPUT_KEY_PRESS | RIGHT);
    assert.equal(input.sample(), RIGHT);
    tap('KeyL');
    assert.equal(input.sample(), INPUT_KEY_PRESS | RIGHT);
    input.keyUp('KeyD');
    assert.equal(input.sample(), 0);
  }
});

test('a paused game consumes every game shortcut before the browser executes it', () => {
  const { input } = setup();
  for (const demo of [false, true]) {
    input.enterMode(0, true, demo);
    for (const code of ['KeyA', 'KeyR', 'KeyS', 'KeyN', 'KeyL', 'KeyG']) {
      input.shortcut(code, () => assert.fail(code));
      assert.equal(input.sample(), INPUT_KEY_PRESS);
      assert.equal(input.sample(), 0);
    }
  }
});

test('demo shortcuts follow LegitKeys before the DEMOKEYS interruption check', () => {
  const { input } = setup();
  const calls = [];
  input.enterMode(0, false, true);
  for (const code of ['KeyS', 'KeyN', 'KeyG', 'KeyL', 'KeyA', 'KeyR']) {
    input.shortcut(code, () => calls.push(code));
    const interrupts = ['KeyN', 'KeyG', 'KeyL'].includes(code);
    assert.equal(input.sample(), interrupts ? INPUT_KEY_PRESS : 0);
  }
  assert.deepEqual(calls, ['KeyS', 'KeyN', 'KeyG', 'KeyA', 'KeyR']);
  input.enterMode(0);
  input.shortcut('KeyL', () => calls.push('KeyL'));
  assert.equal(calls.at(-1), 'KeyL');
  assert.equal(input.sample(), 0);
});

test('mode changes and focus loss discard commands waiting for their first tick', () => {
  const { input, tap } = setup();
  input.enterMode(0, false, true);
  tap('Enter');
  input.enterMode(0);
  assert.equal(input.sample(), 0);
  tap('Escape');
  input.blur();
  assert.equal(input.sample(), 0);
});

test('blur discards held keys and short presses, including subsequent auto-repeat', () => {
  const { input, press, tap } = setup();
  press('ShiftLeft');
  tap('ArrowUp');
  input.blur();
  input.keyDown({ code: 'ArrowUp', repeat: true });
  assert.equal(input.sample(), 0);
});

test('mode changes discard taps and previews still sample held keys', () => {
  const { input, press, tap } = setup();
  for (const mode of [1, 2, 3, 4]) {
    tap('KeyU');
    input.enterMode(mode);
    input.enterMode(0);
    assert.equal(input.sample(), 0);
    input.enterMode(mode);
    tap('ArrowRight');
    assert.equal(input.sample(), 0);
    press('KeyJ');
    assert.equal(input.sample(), LEFT);
    input.keyUp('KeyJ');
    input.enterMode(0);
    assert.equal(input.sample(), 0);
  }
});
