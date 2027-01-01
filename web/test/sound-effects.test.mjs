import assert from 'node:assert/strict';
import test from 'node:test';
import { AppleSpeaker } from '../src/audio.ts';

// Each fake sprite begins at its event ID. Its long duration makes it
// obvious if a previous recording would push later frames into a backlog.
function setup() {
  const starts = [];
  const source = kind => ({
    kind,
    connect() {},
    disconnect() { this.disconnected = true; },
    start(time, offset, duration) {
      Object.assign(this, { time, offset, duration });
      starts.push(this);
    },
    stop(time = clock.currentTime) { this.until = time; },
  });
  const param = { setValueAtTime() {}, exponentialRampToValueAtTime() {} };
  const clock = {
    state: 'running',
    currentTime: 1,
    createBufferSource: () => source('sprite'),
    createOscillator: () => ({ ...source('oscillator'), frequency: param }),
    createGain: () => ({ gain: param, connect() {} }),
  };
  const speaker = new AppleSpeaker();
  speaker.ctx = clock;
  speaker.master = clock.createGain();
  speaker.soundsBuffer = {};
  speaker.soundsMap = {
    '04-gate-closing': { start: 3, end: 5 },
    '20-footstep': { start: 6, end: 8 },
    '30-leveldoor-sliding': { start: 20, end: 22 },
  };
  speaker.musicBuffer = {};
  speaker.musicMap = { '06-danger': { start: 28, end: 30 } };
  return { speaker, clock, starts };
}

function assertOrdered(starts) {
  for (let i = 1; i < starts.length; i++) {
    assert.ok(starts[i - 1].time < starts[i].time);
    assert.equal(starts[i - 1].until, starts[i].time);
  }
}

test('the host keeps PLAYBACK order, duplicates and the following song deadline', () => {
  const { speaker, starts, clock } = setup();
  const ids = [3, 20, 6, 6, 28];
  const playback = speaker.playEvents(Uint8Array.from(ids), 28);
  assert.deepEqual(starts.map(s => s.offset), ids);
  assertOrdered(starts);
  assert.equal(playback.id, 28);
  assert.equal(playback.endsAt, starts.at(-1).time + 2);
  clock.currentTime = playback.endsAt;
  assert.equal(speaker.isPlaying(playback), false);
});

test('32 long effects per frame cannot delay the next frame', () => {
  const { speaker, starts, clock } = setup();
  for (let i = 0; i < 12; i++) {
    speaker.playEvents(new Uint8Array(32).fill(6));
    assert.equal(starts.length, (i + 1) * 32);
    assert.equal(starts[i * 32].time, clock.currentTime + 0.002);
    assert.ok(starts.at(-1).time < clock.currentTime + 1 / 12);
    for (const s of starts.slice(-32, -1)) s.onended();
    clock.currentTime += 1 / 12;
  }
  assertOrdered(starts);
  assert.equal(starts.at(-1).until, undefined);
});

test('two ticks in one animation callback still play their effects in frame order', () => {
  const { speaker, starts, clock } = setup();
  speaker.playEvents(Uint8Array.of(6, 3));
  speaker.playEvents(Uint8Array.of(20, 6));
  assert.deepEqual(starts.map(s => s.offset), [6, 3, 20, 6]);
  assertOrdered(starts);
  assert.ok(starts.at(-1).time < clock.currentTime + 1 / 12);
  clock.currentTime += 1 / 12;
  speaker.playEvents(Uint8Array.of(3));
  assert.equal(starts.at(-1).time, clock.currentTime + 0.002);
});

test('recorded and synthesized effects share the same speaker and ignore a missing song', () => {
  const { speaker, starts } = setup();
  speaker.musicBuffer = null;
  assert.equal(speaker.playEvents(Uint8Array.of(20, 1, 3, 28), 28), undefined);
  assert.deepEqual(starts.map(s => s.kind), ['sprite', 'oscillator', 'sprite']);
  assertOrdered(starts);
  assert.equal(starts.at(-1).until, undefined);
});

test('unlock only replays the latest effects in order, never a missed gameplay song', () => {
  const { speaker, starts, clock } = setup();
  clock.state = 'suspended';
  speaker.playEvents(Uint8Array.of(6, 6));
  const ids = [3, 20, 3, 20, 3, 3];
  speaker.playEvents(Uint8Array.of(...ids, 28), 28);
  assert.deepEqual(starts, []);
  clock.state = 'running';
  speaker.flushPending();
  assert.deepEqual(starts.map(s => s.offset), ids);
  assertOrdered(starts);
  assert.equal(speaker.activeMusic, undefined);
});

for (const [name, vorbis, failures, expected, attempts] of [
  ['uses OGG by default', 'probably', [], ['music.ogg', 'sounds.ogg'], 2],
  ['uses MP3 directly without Vorbis support', '', [], ['music.mp3', 'sounds.mp3'], 2],
  ['retries only the rejected recording', 'maybe', ['music.ogg'], ['music.mp3', 'sounds.ogg'], 3],
  ['keeps the music if effects fail', 'maybe', ['sounds.ogg', 'sounds.mp3'], ['music.ogg'], 3],
]) {
  test(`the intro defaults to sound and ${name}`, async t => {
    const { speaker, clock, starts } = setup();
    speaker.musicBuffer = speaker.soundsBuffer = null;
    const files = ['music.json', 'sounds.json', 'music.ogg', 'sounds.ogg', 'music.mp3', 'sounds.mp3'];
    globalThis.document = { createElement: () => ({ canPlayType: () => vorbis }) };
    t.after(() => { delete globalThis.document; });
    t.mock.method(console, 'warn', () => {});
    t.mock.method(globalThis, 'fetch', async url => {
      const file = url.split('/').at(-1);
      assert.ok(files.includes(file));
      if (file.endsWith('.json')) {
        const key = file === 'music.json' ? '01-prologue-a' : '20-footstep';
        return Response.json({ spritemap: { [key]: { start: 0, end: 1 } } });
      }
      return new Response(file);
    });
    const decoded = [];
    clock.decodeAudioData = async bytes => {
      const file = new TextDecoder().decode(bytes);
      decoded.push(file);
      if (failures.includes(file)) throw new Error('Unsupported recording');
      return { file };
    };
    assert.equal(speaker.muted, false);
    assert.equal(await speaker.prepareIntro(files), true);
    assert.equal(decoded.length, attempts);
    speaker.playEvents(Uint8Array.of(38, 6));
    assert.deepEqual(starts.filter(s => s.kind === 'sprite').map(s => s.buffer.file), expected);
  });
}

test('interrupted audio resumes on return and releases the playback session when muted', async t => {
  const { speaker, clock } = setup();
  const session = navigator.audioSession = { type: 'auto' };
  t.after(() => { delete navigator.audioSession; });
  let resumes = 0;
  clock.resume = async () => { resumes++; clock.state = 'running'; };
  await speaker.prepareIntro();
  assert.equal(session.type, 'playback');
  speaker.pageVisibility(false);
  assert.equal(session.type, 'auto');
  clock.state = 'interrupted';
  speaker.pageVisibility(true);
  assert.equal(session.type, 'playback');
  assert.equal(resumes, 1);
  speaker.setMuted(true);
  clock.state = 'suspended';
  speaker.pageVisibility(true);
  speaker.unlock();
  assert.equal(session.type, 'auto');
  assert.equal(resumes, 1);
  speaker.setMuted(false);
  assert.equal(session.type, 'playback');
  assert.equal(resumes, 2);
});

test('a restricted audio session does not block Web Audio', async t => {
  const { speaker } = setup();
  navigator.audioSession = Object.freeze({ type: 'auto' });
  t.after(() => { delete navigator.audioSession; });
  assert.equal(await speaker.prepareIntro(), true);
  speaker.setMuted(true);
  assert.equal(navigator.audioSession.type, 'auto');
});

test('a suspended intro resumes once with audio unless the visitor explicitly mutes it', async () => {
  for (const muted of [false, true]) {
    const { speaker, starts, clock } = setup();
    clock.state = 'suspended';
    clock.resume = async () => { clock.state = 'running'; };
    speaker.musicMap = { '01-prologue-a': { start: 0, end: 1 } };
    assert.equal(await speaker.prepareIntro(), false);
    speaker.setMuted(muted);
    speaker.playEvents(Uint8Array.of(38));
    await Promise.resolve();
    assert.equal(starts.length, muted ? 0 : 1);
    if (!muted) assert.equal(starts[0].buffer, speaker.musicBuffer);
  }
});

test('controller feedback uses one short effect and respects mute and sound settings', () => {
  const { speaker, starts } = setup();
  speaker.playControlTone();
  assert.equal(starts[0].kind, 'oscillator');
  assert.ok(starts[0].until - starts[0].time < 0.01);
  speaker.toggleSfx();
  speaker.playControlTone();
  speaker.setMuted(true);
  speaker.toggleSfx();
  speaker.playControlTone();
  assert.equal(starts.length, 1);
});

test('muting or disabling sound cancels future slots, current effects and locked events', () => {
  for (const silence of [s => s.setMuted(true), s => s.toggleSfx()]) {
    const { speaker, starts, clock } = setup();
    speaker.playEvents(Uint8Array.of(3, 1, 6));
    clock.state = 'suspended';
    speaker.playEvents(Uint8Array.of(20));
    silence(speaker);
    speaker.playEvents(Uint8Array.of(20, 6));
    assert.deepEqual(speaker.pendingQueue, []);
    assert.equal(starts.length, 3);
    assert.ok(starts.every(s => s.disconnected && s.until === clock.currentTime));
  }
});
