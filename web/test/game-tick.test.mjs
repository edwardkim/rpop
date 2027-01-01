import assert from 'node:assert/strict';
import test from 'node:test';
import { AppleSpeaker } from '../src/audio.ts';
import { createGameTick } from '../src/game-tick.ts';
import { createKeyboardInput, INPUT_KEY_PRESS, INPUT_PAUSE, INPUT_RESTART } from '../src/keyboard-input.ts';

// Drive the real dispatch and completion checks with a fake clock. No audio
// files, oscillators or browser audio device are used.
function setup(events = [35]) {
  const clock = {
    state: 'running',
    currentTime: 1,
    createBufferSource: () => ({
      playbackRate: { setValueAtTime() {} },
      connect() {}, start() {}, stop() {}, disconnect() {},
    }),
    createGain: () => ({ gain: {}, connect() {} }),
  };
  const speaker = new AppleSpeaker();
  speaker.ctx = clock;
  speaker.master = { gain: { setValueAtTime() {} } };
  speaker.musicBuffer = {};
  speaker.musicMap = new Proxy({}, { get: () => ({ start: 0, end: 2 }) });
  speaker.playFallback = () => { speaker.lastScheduledEnd = clock.currentTime + 2; };

  const scene = { mode: 0, level: 13, room: 1, cue: 35 };
  const ticks = [];
  const tick = createGameTick({
    view_mode: () => scene.mode,
    set_cutscene_playing: active => { scene.cutscenePlaying = active; },
    music_wait_cue: () => scene.level === 13 && scene.room === 1 ? scene.cue : 0,
    tick_music: () => ticks.push('torch'),
    take_audio_events: () => Uint8Array.from(events.splice(0)),
  }, speaker, { tick: mask => ticks.push(mask) });
  return { scene, clock, speaker, tick, ticks };
}

test('the boss cue advances torches alone and discards short presses until its audio deadline', () => {
  const { tick, ticks, clock, speaker } = setup([35, 1]);
  const keys = createKeyboardInput();
  keys.enterMode(0);
  tick(keys.sample());
  keys.keyDown({ code: 'ArrowUp', repeat: false });
  keys.keyUp('ArrowUp');
  tick(keys.sample());
  clock.currentTime = speaker.activeMusic.endsAt - 0.001;
  tick(keys.sample());
  clock.currentTime = speaker.activeMusic.endsAt;
  tick(keys.sample());
  assert.deepEqual(ticks, [0, 'torch', 'torch', 0]);
});

test('a matching playback needs a gameplay cue from the engine to hold input', () => {
  for (const [mode, level, id] of [[3, 13, 35], [4, 13, 35], [0, 12, 35], [0, 13, 43]]) {
    const { scene, tick, ticks } = setup([id]);
    Object.assign(scene, { mode, level });
    tick(0);
    Object.assign(scene, { mode: 0, level: 13 });
    tick(1);
    assert.deepEqual(ticks, [0, 1]);
  }
});

test('a death cue holds gameplay only until its own playback ends', () => {
  for (const id of [17, 36, 37]) {
    const { scene, tick, ticks, clock, speaker } = setup([id]);
    scene.cue = id;
    tick(0);
    tick(1);
    clock.currentTime = speaker.activeMusic.endsAt;
    tick(0);
    assert.deepEqual(ticks, [0, 'torch', 0]);
  }
});

test('unlocking a queued cue later cannot put play on hold', () => {
  const { speaker, clock, tick, ticks } = setup();
  clock.state = 'suspended';
  tick(0);
  clock.state = 'running';
  speaker.flushPending();
  assert.equal(speaker.activeMusic, undefined);
  tick(1);
  tick(2);
  assert.deepEqual(ticks, [0, 1, 2]);
});

test('a late decode of intro audio cannot displace the opening warning', () => {
  const { speaker, clock, scene, tick, ticks } = setup([28]);
  clock.state = 'suspended';
  speaker.playEvents(Uint8Array.of(38, 1));
  speaker.stopMusic();
  assert.deepEqual(speaker.pendingQueue, [1]);
  scene.cue = 28;
  clock.state = 'running';
  tick(0);
  speaker.flushPending();
  tick(0);
  assert.equal(speaker.activeMusic.id, 28);
  assert.deepEqual(ticks, [0, 'torch']);
});

test('missing or disabled gameplay recordings neither synthesize nor hold a frame', () => {
  for (const silence of [
    s => { s.musicBuffer = null; },
    s => { s.musicMap = {}; },
    s => s.toggleMusic(),
    s => s.toggleSfx(),
  ]) {
    const { speaker, tick, ticks } = setup();
    speaker.playFallback = () => assert.fail('unexpected fallback');
    silence(speaker);
    tick(0);
    speaker.flushPending();
    tick(1);
    assert.equal(speaker.activeMusic, undefined);
    assert.deepEqual(ticks, [0, 1]);
  }
});

test('muting, replacing or stopping playback and changing scenes release the wait', () => {
  for (const interrupt of [
    ({ speaker }) => speaker.setMuted(true),
    ({ speaker }) => speaker.toggleMusic(),
    ({ speaker }) => speaker.toggleSfx(),
    ({ speaker }) => speaker.stopMusic(),
    ({ speaker }) => speaker.playEvents(Uint8Array.of(35)),
    ({ speaker }) => speaker.playEvents(Uint8Array.of(43)),
    ({ clock }) => { clock.state = 'suspended'; },
    ({ scene }) => { scene.mode = 3; },
    ({ scene }) => { scene.level = 14; },
    ({ scene }) => { scene.room = 2; },
  ]) {
    const game = setup();
    game.tick(0);
    game.tick(1);
    interrupt(game);
    game.tick(2);
    assert.deepEqual(game.ticks, [0, 'torch', 2]);
  }
});

test('MUSICKEYS ignores restart, freezes on Escape and consumes the resume key', () => {
  const { tick, ticks, speaker, clock } = setup();
  tick(0);
  tick(INPUT_RESTART);
  tick(INPUT_KEY_PRESS | INPUT_PAUSE);
  assert.equal(speaker.songPaused, true);
  clock.currentTime += 10;
  tick(0);
  tick(INPUT_KEY_PRESS | INPUT_RESTART);
  assert.equal(speaker.songPaused, false);
  tick(0);
  clock.currentTime += 2.01;
  tick(1);
  assert.deepEqual(ticks, [0, 'torch', 'torch', 'torch', 1]);
});

test('the active sprite ending early resumes gameplay', () => {
  const { speaker, clock, tick, ticks } = setup();
  const source = { connect() {}, start() {} };
  clock.createBufferSource = () => source;
  clock.createGain = () => ({ gain: {}, connect() {} });
  speaker.musicBuffer = {};
  speaker.musicMap = new Proxy({}, { get: () => ({ start: 0, end: 5 }) });
  tick(0);
  tick(1);
  source.onended();
  tick(2);
  assert.deepEqual(ticks, [0, 'torch', 2]);
});

test('disabling music disconnects scheduled fallback sources and leaves effects alone', () => {
  const { speaker, clock } = setup([]);
  speaker.musicBuffer = null;
  const disconnected = [];
  speaker.playFallback = id => {
    if (speaker.schedulingMusic) {
      speaker.musicOscillators.add({ disconnect: () => disconnected.push(id) });
    }
    speaker.lastScheduledEnd = clock.currentTime + 2;
  };
  speaker.playEvents(Uint8Array.of(35, 23));
  speaker.toggleMusic();
  assert.deepEqual(disconnected, [35]);
});

test('a short fallback keeps the reading interval and a missing curtain recording stays silent', () => {
  const { speaker } = setup([]);
  speaker.musicBuffer = null;
  const synthesized = [];
  const frames = [];
  const events = [44, 55];
  let cue = 44;
  speaker.playFallback = id => {
    synthesized.push(id);
    speaker.lastScheduledEnd = 8;
  };
  const tick = createGameTick({
    view_mode: () => 4,
    music_wait_cue: () => cue,
    take_audio_events: () => Uint8Array.of(events.shift()),
    epilogue_playing: () => assert.fail('short fallback replaced the reading interval'),
  }, speaker, { tick: mask => frames.push(mask) });
  tick(0);
  cue = 55;
  tick(0);
  assert.deepEqual(frames, [0, 0]);
  assert.deepEqual(synthesized, [44]);
  assert.equal(speaker.activeMusic, undefined);
});
