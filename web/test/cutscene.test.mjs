import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { AppleSpeaker } from '../src/audio.ts';
import { createGameTick } from '../src/game-tick.ts';
import { createKeyboardInput } from '../src/keyboard-input.ts';
import { initSync, PopWasm } from '../src/pkg/pop_wasm.js';
import { createSceneInput } from '../src/scene-input.ts';

initSync({ module: readFileSync(new URL('../src/pkg/pop_wasm_bg.wasm', import.meta.url)) });

// Real WASM and event dispatch. The fake device records starts and stops
// without loading recordings or synthesizing any audio.
function setup(t) {
  const engine = new PopWasm();
  t.after(() => engine.free());
  const speaker = new AppleSpeaker();
  const starts = [], stops = [], rates = [];
  const device = {
    currentTime: 1, state: 'running',
    createGain: () => ({ gain: {}, connect() {} }),
    createBufferSource: () => ({
      playbackRate: { setValueAtTime: value => rates.push(value) },
      start() { starts.push(this.buffer); },
      stop() { stops.push(this.buffer); },
      connect() {}, disconnect() {},
    }),
  };
  speaker.ctx = device;
  speaker.master = { gain: { setValueAtTime() {} } };
  speaker.musicBuffer = 'music';
  speaker.soundsBuffer = 'door';
  const span = { start: 0, end: 2 };
  speaker.musicMap = {
    '03-princess': span, '21-embrace': span, '05-heartbeat-1': span, '06-danger': span,
  };
  speaker.soundsMap = { '27-princess-door-opening': span };
  speaker.playFallback = () => {};
  const input = createSceneInput(engine, () => speaker.stopMusic());
  const tick = createGameTick(engine, speaker, input);
  const step = n => { for (let i = 0; i < n; i++) tick(0); };
  const keyboard = createKeyboardInput();
  const tap = code => {
    keyboard.enterMode(engine.view_mode(), engine.paused(), false, engine.title_sequence());
    const event = { code, repeat: false, preventDefault() {} };
    if (!input.keyDown(event)) keyboard.keyDown(event);
    keyboard.keyUp(code);
    tick(keyboard.sample());
  };
  return { engine, tick, step, speaker, device, starts, stops, rates, tap, input };
}

test('the embrace holds Cut 7 until its own recording ends, then runs 42 more frames', t => {
  const { engine, step, device, starts, speaker } = setup(t);
  const level = new Uint8Array(2304);
  level.fill(1, 0, 720);
  level.fill(30, 2119, 2143);
  level.set([5, 5], 2112);
  engine.load_level(14, level);
  engine.select_level(14);
  engine.take_audio_events();
  step(1);
  assert.equal(engine.current_cutscene(), 7);
  assert.ok(engine.cutscene_frame_ms() < 1000 / 12);
  step(31);
  assert.deepEqual(starts, []);
  step(1);
  assert.deepEqual(starts, ['music']);
  assert.equal(engine.music_wait_cue(), 34);
  assert.equal(engine.cutscene_frame_ms(), 1000 / 12);
  const end = speaker.activeMusic.endsAt;
  device.currentTime = end - 0.001;
  step(80);
  assert.equal(engine.music_wait_cue(), 34);
  device.currentTime = end;
  step(41);
  assert.equal(engine.view_mode(), 3);
  assert.equal(engine.music_wait_cue(), 0);
  step(1);
  assert.equal(engine.view_mode(), 4);
  assert.equal(engine.title_screen(), 8);
});

test('the door uses the effects recording and preview navigation cancels its wait', t => {
  const { engine, tick, step, speaker, starts, stops, tap } = setup(t);
  engine.select_cutscene(0);
  step(2);
  assert.equal(engine.music_wait_cue(), 40);
  tap('KeyQ'); // interrupt the song only
  step(13);
  assert.deepEqual(starts, ['music', 'door']);
  assert.deepEqual(stops, ['music']);
  assert.equal(engine.music_wait_cue(), 54);
  step(20);
  assert.equal(engine.music_wait_cue(), 54);
  tick(2); // hold Right to browse to the next preview
  assert.equal(engine.current_cutscene(), 1);
  assert.deepEqual(stops, ['music', 'door']);
  assert.equal(speaker.activeMusic, undefined);
});

test('locked, muted, disabled and missing recordings use the 50-frame delay exactly once', t => {
  for (const disable of [
    g => { g.device.state = 'suspended'; },
    g => g.speaker.setMuted(true),
    g => g.speaker.toggleSfx(),
    g => g.speaker.toggleMusic(),
    g => { g.speaker.musicMap = {}; },
  ]) {
    const g = setup(t);
    disable(g);
    g.speaker.playFallback = () => assert.fail('no synthesized cutscene substitute');
    g.engine.select_cutscene(5);
    g.step(2);
    assert.equal(g.engine.music_wait_cue(), 33);
    const locked = g.device.state === 'suspended';
    g.device.state = 'running';
    g.speaker.flushPending();
    g.step(61);
    assert.equal(g.engine.music_wait_cue(), 0);
    assert.deepEqual(g.starts, []);
    g.step(1);
    assert.equal(g.engine.music_wait_cue(), 28);
    // A later, distinct cue can start normally after unlock.
    assert.deepEqual(g.starts, locked ? ['music'] : []);
  }
});

test('a started cue never also incurs its silent wait, even after mute or suspension', t => {
  for (const stop of [
    g => g.speaker.setMuted(true),
    g => g.speaker.toggleSfx(),
    g => g.speaker.toggleMusic(),
    g => { g.device.state = 'suspended'; },
    g => g.speaker.activeMusicNode.onended(),
  ]) {
    const g = setup(t);
    g.engine.select_cutscene(5);
    g.step(2);
    assert.deepEqual(g.starts, ['music']);
    stop(g);
    g.step(12);
    assert.equal(g.engine.music_wait_cue(), 28);
  }
});

test('intro music accepts Escape and a fresh key starts the game from the frozen scene', t => {
  const { engine, step, tap, input, stops, rates, device } = setup(t);
  engine.start_attract_mode();
  engine.take_audio_events();
  step(17 + 30 + 16 + 30 + 14 + 53 + 95 + 2);
  assert.equal(engine.view_mode(), 3);
  assert.equal(engine.title_sequence(), 1);
  assert.equal(engine.music_wait_cue(), 40);
  tap('Escape');
  assert.ok(engine.paused());
  assert.equal(input.click(), false);
  device.currentTime += 10;
  step(10);
  tap('Escape');
  assert.equal(engine.paused(), false);
  step(2);
  assert.equal(engine.music_wait_cue(), 40);
  assert.deepEqual(rates, [0, 1]);
  tap('Escape');
  tap('Enter');
  assert.equal(engine.current_level(), 1);
  assert.equal(engine.view_mode(), 0);
  assert.equal(engine.paused(), false);
  assert.deepEqual(stops, ['music']);
});
