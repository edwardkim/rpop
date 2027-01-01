/**
 * Web Audio playback for the staged PrinceJS recordings.
 * Gameplay and cutscene waits require a ready recording and both sound switches.
 * Other events can use synthesized effects while the recordings are unavailable.
 */

interface SpriteEntry {
  start: number;
  end: number;
  loop?: boolean;
}

interface AudioSpriteManifest {
  spritemap: Record<string, SpriteEntry>;
}

export interface MusicPlayback {
  readonly id: number;
  readonly endsAt: number;
  readonly fallback?: boolean;
  readonly blocking?: boolean;
}

export const EPILOGUE = 44;
export const CURTAIN = 55;
const PRINCESS_DOOR = 54;
const FRAME_SECONDS = 1 / 12; // Host gameplay cadence (main.ts).

const MUSIC_SPRITE_BY_ID: Record<number, string> = {
  15: '11-prince', // LevelFanfare
  16: '22-epilogue', // VictoryFanfare
  17: '07-accident', // DeathTune
  24: '10-victory-2', // SwordPickupMusic
  25: '09-victory-1', // ExitOpenMusic
  26: '10-victory-2', // UpstairsMusic
  27: '09-victory-1', // GuardDefeatMusic
  28: '06-danger', // DangerMusic
  29: '11-prince', // RejoinMusic
  30: '14-potion-2', // LifePotionMusic
  31: '08-potion-1', // ShortPotionMusic
  32: '17-timer', // TimerMusic
  33: '05-heartbeat-1', // HeartbeatMusic
  34: '21-embrace', // EmbraceMusic
  35: '04-jaffar-1', // JaffarMusic
  36: '13-heroic-death', // HeroicDeathMusic
  37: '15-the-shadow', // ShadowDeathMusic
  38: '01-prologue-a', // PrologueAMusic
  39: '02-prologue-b', // PrologueBMusic
  40: '03-princess', // PrincessMusic
  41: '16-float', // FloatMusic
  42: '18-tragic-end', // TragicEndMusic
  43: '20-jaffar-dead', // JaffarDeadMusic
  [EPILOGUE]: '22-epilogue',
  [CURTAIN]: 'curtain', // Optional local recording, no synthesized replacement
  56: 'buildup',
  57: 'magic',
  58: 'start-timer',
};

const SFX_SPRITE_BY_ID: Record<number, string> = {
  1: '19-button-pressed', // PlateDown
  2: '19-button-pressed', // PlateUp
  3: '04-gate-closing', // GateDown
  4: '05-gate-opening', // GateUp
  5: '07-gate-stop', // GateSlam
  6: '20-footstep', // Footstep
  7: '08-bumped', // BumpWall
  8: '10-sword-vs-sword', // SwordClash
  9: '03-loose-shake-1', // LooseFloorShake (cycled across 1/2/3)
  10: '02-tile-crashing', // LooseFloorCrash
  11: '26-spikes', // SpikeOut
  12: '24-chomper', // ChopperSlice
  13: '31-drink', // PotionDrink
  14: '15-soft-land', // Splash
  18: '01-fell-to-death', // Splat
  19: '22-jump-through-mirror', // MirrorCrack
  20: '30-leveldoor-sliding', // RaisingExit
  21: '06-gate-closing-fast', // LoweringGate
  22: '33-spiked', // Impaled
  23: '32-blink', // FlashMsg
  45: '09-grab', // GrabLedge
  46: '16-draw-sword', // DrawSword
  47: '11-sword-moving', // SwordSwing
  48: '12-guard-hurt', // GuardHurt
  49: '13-kid-hurt', // KidHurt
  50: '14-medium-land', // MediumLand
  51: '25-hard-land', // HardLand
  52: '23-chomped', // Chomped
  53: '21-skel-alive', // SkelAlive
  54: '27-princess-door-opening', // PrincessDoorOpen
};

const LOOSE_SHAKE_KEYS = ['03-loose-shake-1', '18-loose-shake-2', '17-loose-shake-3'];

export class AppleSpeaker {
  private ctx: AudioContext | null = null;
  private master: GainNode | null = null;
  private pendingQueue: number[] = [];
  private onStateChange: (() => void) | null = null;

  private previousSessionType?: string;
  private musicMap: Record<string, SpriteEntry> | null = null;
  private soundsMap: Record<string, SpriteEntry> | null = null;
  private musicBuffer: AudioBuffer | null = null;
  private soundsBuffer: AudioBuffer | null = null;
  private activeMusicNode: AudioBufferSourceNode | null = null;
  private activeMusic?: MusicPlayback;
  private pausedAt?: number;
  private pausedSeconds = 0;
  private lastScheduledEnd = 0;
  private schedulingMusic = false;
  private readonly musicOscillators = new Set<OscillatorNode>();
  private readonly effects = new Map<AudioScheduledSourceNode, number>();
  private nextEffectTime = 0;
  private looseShakeIdx = 0;

  public muted = false;
  public sfxEnabled = true;
  public musicEnabled = true;

  public setStateListener(cb: () => void): void {
    this.onStateChange = cb;
  }

  public isRunning(): boolean {
    return this.ctx !== null && this.ctx.state === 'running';
  }

  public hasOriginalAudio(): boolean {
    return this.musicBuffer !== null || this.soundsBuffer !== null;
  }

  /** WebKit may route the default session like ambient audio, even while running. */
  private playbackSession(active: boolean): void {
    try {
      const session = (globalThis.navigator as Navigator & {
        audioSession?: { type: string };
      })?.audioSession;
      if (!session) return;
      if (active && session.type !== 'playback') {
        const previous = session.type;
        session.type = 'playback';
        this.previousSessionType = previous;
      } else if (!active && this.previousSessionType !== undefined) {
        if (session.type === 'playback') session.type = this.previousSessionType;
        this.previousSessionType = undefined;
      }
    } catch {
      // Some browsers expose a read-only or restricted audio session.
    }
  }

  public pageVisibility(visible: boolean): void {
    if (this.muted || !this.ctx) return;
    this.playbackSession(visible);
    // On iOS a tab switch, screen lock or phone call can leave Web Audio interrupted.
    if (visible && !this.isRunning()) this.unlock();
  }

  private async loadRecording(
    ctx: AudioContext, files: readonly string[], name: 'music' | 'sounds', formats: string[]
  ): Promise<void> {
    if (!files.includes(`${name}.json`)) return;
    const response = await fetch(`./assets/audio/${name}.json`);
    if (!response.ok) throw new Error(`${name}.json (HTTP ${response.status})`);
    const { spritemap } = await response.json() as AudioSpriteManifest;
    for (const format of formats) {
      const file = `${name}.${format}`;
      if (!files.includes(file)) continue;
      try {
        const res = await fetch(`./assets/audio/${file}`);
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        const buffer = await ctx.decodeAudioData(await res.arrayBuffer());
        if (name === 'music') {
          this.musicMap = spritemap;
          this.musicBuffer = buffer;
        } else {
          this.soundsMap = spritemap;
          this.soundsBuffer = buffer;
        }
        return;
      } catch (err) {
        // canPlayType is only a hint. Web Audio may still reject a particular file.
        console.warn('Audio format unavailable', file, err);
      }
    }
  }

  private static isMusic(id: number): boolean {
    return Object.hasOwn(MUSIC_SPRITE_BY_ID, id);
  }

  private ensureContext(): AudioContext | null {
    if (this.ctx && this.ctx.state !== 'closed') return this.ctx;
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return null;

    const ctx = new AudioCtx();
    const master = ctx.createGain();
    master.gain.value = this.muted ? 0 : 0.78;
    master.connect(ctx.destination);

    ctx.addEventListener('statechange', () => {
      if (ctx.state === 'running') {
        this.flushPending();
      }
      this.onStateChange?.();
    });

    this.ctx = ctx;
    this.master = master;
    return ctx;
  }

  /** Decode before advancing the title. A suspended context needs a gesture. */
  public async prepareIntro(files: readonly string[] = []): Promise<boolean> {
    this.playbackSession(!this.muted && !globalThis.document?.hidden);
    const ctx = this.ensureContext();
    if (!ctx) {
      this.playbackSession(false);
      return true;
    }
    if (files.length) {
      const vorbis = document.createElement('audio').canPlayType('audio/ogg; codecs="vorbis"');
      const formats = vorbis ? ['ogg', 'mp3'] : ['mp3', 'ogg'];
      await Promise.all((['music', 'sounds'] as const).map(name =>
        this.loadRecording(ctx, files, name, formats)
          .catch(err => console.warn('Audio pack unavailable', name, err))
      ));
      this.onStateChange?.();
    }
    return ctx.state === 'running';
  }

  public unlock(): void {
    if (this.muted || globalThis.document?.hidden) return;
    this.playbackSession(true);
    const ctx = this.ensureContext();
    if (!ctx) {
      this.playbackSession(false);
      return;
    }

    if (ctx.state === 'running') {
      this.flushPending();
      this.onStateChange?.();
      return;
    }

    ctx
      .resume()
      .then(() => {
        if (ctx.state === 'running') {
          this.flushPending();
        }
        this.onStateChange?.();
      })
      .catch(() => {
        // Still waiting for an eligible user gesture.
      });
  }

  public stopMusic(expected?: MusicPlayback): void {
    if (expected && this.activeMusic !== expected) return;
    // An abandoned intro must not replace a new song on resume.
    this.pendingQueue = this.pendingQueue.filter(id => !AppleSpeaker.isMusic(id));
    this.activeMusic = undefined;
    this.pausedAt = undefined;
    this.pausedSeconds = 0;
    this.lastScheduledEnd = 0;
    // A fallback cue can still have future sources queued when play resumes.
    for (const source of this.musicOscillators) source.disconnect();
    this.musicOscillators.clear();
    if (this.activeMusicNode) {
      try {
        this.activeMusicNode.stop();
      } catch {
        // Already stopped
      }
      this.activeMusicNode.disconnect();
      this.activeMusicNode = null;
    }
  }

  public setMuted(muted: boolean): void {
    this.muted = muted;
    if (this.master && this.ctx) {
      this.master.gain.setValueAtTime(muted ? 0 : 0.78, this.ctx.currentTime);
    }
    if (!muted) {
      this.unlock();
    } else {
      this.stopMusic();
      this.stopEffects();
      this.pendingQueue.length = 0;
      this.playbackSession(false);
    }
    this.onStateChange?.();
  }

  public toggleSfx(): boolean {
    this.sfxEnabled = !this.sfxEnabled;
    if (!this.sfxEnabled) {
      this.stopEffects();
      if (this.activeMusic?.blocking) this.stopMusic();
    }
    if (this.sfxEnabled && !this.muted) {
      this.playUnlockBeep();
    }
    this.onStateChange?.();
    return this.sfxEnabled;
  }

  public toggleMusic(): boolean {
    this.musicEnabled = !this.musicEnabled;
    if (!this.musicEnabled) {
      this.stopMusic();
    } else if (!this.muted) {
      this.playUnlockBeep();
    }
    this.onStateChange?.();
    return this.musicEnabled;
  }

  public isPlaying(playback: MusicPlayback): boolean {
    return !this.muted && this.musicEnabled && this.activeMusic === playback
      && this.ctx?.state === 'running'
      && (this.pausedAt ?? this.ctx.currentTime) < playback.endsAt + this.pausedSeconds;
  }

  public get blockingSong(): boolean {
    return !!this.activeMusic?.blocking && this.isPlaying(this.activeMusic);
  }

  public get songPaused(): boolean {
    return this.pausedAt !== undefined;
  }

  // MUSICKEYS stops advancing the current song until the next key.
  // Hold this source alone so the browser's audio context stays available.
  public pauseSong(paused: boolean): void {
    if (!this.activeMusic?.blocking || !this.activeMusicNode || !this.ctx) return;
    if (paused === (this.pausedAt !== undefined)) return;
    const now = this.ctx.currentTime;
    this.activeMusicNode.playbackRate.setValueAtTime(paused ? 0 : 1, now);
    if (this.pausedAt !== undefined) this.pausedSeconds += now - this.pausedAt;
    this.pausedAt = paused ? now : undefined;
  }

  // SongCues and PlaySong use only a ready local recording. PlaySongI
  // treats even the door sound as an interruptible song.
  private playBlockingSong(id: number, start: number): void {
    this.stopMusic();
    if (!this.musicEnabled || !this.sfxEnabled) return;
    const started = id === PRINCESS_DOOR
      ? this.playSprite(this.soundsBuffer, this.soundsMap, SFX_SPRITE_BY_ID[id], true, start)
      : this.playSprite(this.musicBuffer, this.musicMap, MUSIC_SPRITE_BY_ID[id], true, start);
    if (started) {
      this.endEffectsAt(start);
      this.activeMusic = { id, endsAt: this.lastScheduledEnd, blocking: true };
    }
  }

  /** Only return music started by this batch. A queued event may start much later. */
  public playEvents(events: Uint8Array, blockingCue = 0): MusicPlayback | undefined {
    if (this.muted) return;
    // Keep just the last frame of effects while locked, including duplicates.
    // Resuming audio must not play old footsteps over a newer frame.
    if (this.pendingQueue.length) this.pendingQueue = this.pendingQueue.filter(AppleSpeaker.isMusic);
    if (events.length === 0) return;

    if (!this.ctx || this.ctx.state !== 'running') {
      for (const id of events) {
        if (id === blockingCue) continue;
        if (AppleSpeaker.isMusic(id)) {
          // Keep only the most recent music cue while locked so intro starts cleanly on unlock
          this.pendingQueue = this.pendingQueue.filter((x) => !AppleSpeaker.isMusic(x));
          this.pendingQueue.push(id);
        } else if (this.sfxEnabled) {
          this.pendingQueue.push(id);
        }
      }
      return;
    }

    const previous = this.activeMusic;
    // Rust already returned SOUND.S PLAYBACK order. Two ticks may land
    // in one animation callback. Start after the previous onset and use
    // the rest of this tick, allowing at least 1 ms between effects.
    const now = this.ctx.currentTime + 0.002;
    const start = Math.max(now, this.nextEffectTime);
    const slot = Math.max(0.001, (now + FRAME_SECONDS - start) / events.length);
    let i = 0;
    for (const id of events) {
      const when = start + i++ * slot;
      if (id === blockingCue) this.playBlockingSong(id, when);
      else this.playSound(id, when);
    }
    if (this.activeMusic !== previous) return this.activeMusic;
  }

  /** GRAFIX.S GTONE bypasses the frame's sound table for controller commands. */
  public playControlTone(): void {
    if (this.muted || !this.sfxEnabled || !this.ctx || this.ctx.state !== 'running') return;
    const start = Math.max(this.ctx.currentTime + 0.002, this.nextEffectTime);
    this.beginEffect(start);
    // Approximately 157 cycles per speaker toggle, 50 toggles at 1.023 MHz.
    const halfPeriod = 157 / 1023000;
    this.playNoteSequence([[0.5 / halfPeriod, 50 * halfPeriod]], 0.12, start);
  }

  public playUnlockBeep(): void {
    if (this.muted) return;
    if (!this.ctx || this.ctx.state !== 'running') {
      if (this.pendingQueue.length === 0) {
        this.pendingQueue.push(15);
      }
      this.unlock();
      return;
    }
    if (this.pendingQueue.length > 0) {
      this.flushPending();
      return;
    }
    this.playNoteSequence(
      [
        [440, 0.06],
        [587.33, 0.09],
      ],
      0.22
    );
  }

  private flushPending(): void {
    if (this.muted || !this.ctx || this.ctx.state !== 'running') return;
    if (this.pendingQueue.length === 0) return;
    const queued = this.pendingQueue.splice(0, this.pendingQueue.length);
    this.playEvents(Uint8Array.from(queued));
  }

  private trackEffect(source: AudioScheduledSourceNode, end: number): void {
    this.effects.set(source, end);
    source.onended = () => this.effects.delete(source);
  }

  private beginEffect(start: number): void {
    this.endEffectsAt(start);
    this.nextEffectTime = start + 0.001;
  }

  // The Apple II speaker plays one effect at a time. Let the last tail
  // ring until its natural end or the next effect, even across frames.
  private endEffectsAt(when: number): void {
    for (const [source, end] of this.effects) {
      if (end > when) {
        source.stop(when);
        this.effects.set(source, when);
      }
    }
  }

  private stopEffects(): void {
    this.nextEffectTime = 0;
    this.pendingQueue = this.pendingQueue.filter(AppleSpeaker.isMusic);
    for (const source of this.effects.keys()) {
      source.stop();
      source.disconnect();
    }
    this.effects.clear();
  }

  private playSprite(
    buffer: AudioBuffer | null,
    map: Record<string, SpriteEntry> | null,
    key: string | undefined,
    isMusic: boolean,
    start: number
  ): boolean {
    if (!this.ctx || !this.master || !buffer || !map || !key) return false;
    const entry = map[key];
    if (!entry) return false;
    const dur = Math.max(0.02, entry.end - entry.start);

    const src = this.ctx.createBufferSource();
    src.buffer = buffer;
    const gain = this.ctx.createGain();
    gain.gain.value = isMusic ? 0.65 : 0.85;
    src.connect(gain);
    gain.connect(this.master);

    if (isMusic) {
      this.lastScheduledEnd = start + dur;
      this.activeMusicNode = src;
      src.onended = () => {
        if (this.activeMusicNode === src) {
          this.activeMusicNode = null;
          this.activeMusic = undefined;
        }
      };
    } else this.trackEffect(src, start + dur);

    src.start(start, entry.start, dur);
    return true;
  }

  private playNoteSequence(notes: Array<[number, number]>, vol = 0.24, effectStart?: number): void {
    if (!this.ctx || !this.master) return;
    let t = effectStart ?? this.ctx.currentTime + 0.005;
    for (const [freq, dur] of notes) {
      if (freq > 0) {
        const osc = this.ctx.createOscillator();
        const gain = this.ctx.createGain();
        osc.type = 'square';
        osc.frequency.setValueAtTime(freq, t);
        gain.gain.setValueAtTime(vol, t);
        gain.gain.setValueAtTime(vol, t + dur * 0.75);
        gain.gain.exponentialRampToValueAtTime(0.001, t + dur * 0.96);
        osc.connect(gain);
        gain.connect(this.master);
        if (this.schedulingMusic) {
          this.musicOscillators.add(osc);
          osc.onended = () => this.musicOscillators.delete(osc);
        } else if (effectStart !== undefined) this.trackEffect(osc, t + dur);
        osc.start(t);
        osc.stop(t + dur);
      }
      t += dur;
    }
    this.lastScheduledEnd = t;
  }

  private playSound(soundId: number, start: number): void {
    if (!this.ctx || !this.master) return;

    const isMus = AppleSpeaker.isMusic(soundId);
    if (isMus && !this.musicEnabled) return;
    if (!isMus && !this.sfxEnabled) return;

    // 1. Try authentic original OGG audio sprite pack first
    if (isMus) {
      this.stopMusic();
      const key = MUSIC_SPRITE_BY_ID[soundId];
      const fallback = !this.playSprite(this.musicBuffer, this.musicMap, key, true, start);
      if (fallback) {
        if (soundId >= CURTAIN) return;
        this.schedulingMusic = true;
        try {
          this.playFallback(soundId);
        } finally {
          this.schedulingMusic = false;
        }
      }
      this.activeMusic = { id: soundId, endsAt: this.lastScheduledEnd, fallback };
      return;
    }

    let key = SFX_SPRITE_BY_ID[soundId];
    if (soundId === 9) {
      key = LOOSE_SHAKE_KEYS[this.looseShakeIdx % LOOSE_SHAKE_KEYS.length];
      this.looseShakeIdx++;
    }
    this.beginEffect(start);
    if (!this.playSprite(this.soundsBuffer, this.soundsMap, key, false, start)) {
      this.playFallback(soundId, start);
    }
  }

  private playFallback(soundId: number, effectStart?: number): void {
    if (!this.ctx || !this.master) return;

    // 2. Fallback: Authentic Apple II 1-bit square-wave synthesis (`SOUNDNAMES.S`)
    switch (soundId) {
      case 15:
      case 38: // LevelFanfare / PrologueA
        this.playNoteSequence([
          [293.66, 0.11],
          [311.13, 0.11],
          [369.99, 0.16],
          [440.0, 0.24],
        ]);
        return;
      case 16:
      case 44: // VictoryFanfare / Epilogue
        this.playNoteSequence([
          [293.66, 0.12],
          [369.99, 0.12],
          [440.0, 0.12],
          [587.33, 0.22],
          [523.25, 0.12],
          [587.33, 0.38],
        ]);
        return;
      case 17:
      case 42: // DeathTune / TragicEnd
        this.playNoteSequence([
          [311.13, 0.18],
          [293.66, 0.18],
          [261.63, 0.18],
          [220.0, 0.42],
        ]);
        return;
      case 24: // SwordPickupMusic
        this.playNoteSequence([
          [329.63, 0.1],
          [392.0, 0.1],
          [493.88, 0.12],
          [659.25, 0.26],
        ]);
        return;
      case 25: // ExitOpenMusic
        this.playNoteSequence([
          [293.66, 0.12],
          [349.23, 0.12],
          [440.0, 0.22],
        ]);
        return;
      case 26:
      case 43: // UpstairsMusic / JaffarDeadMusic
        this.playNoteSequence([
          [293.66, 0.1],
          [369.99, 0.1],
          [440.0, 0.1],
          [554.37, 0.12],
          [587.33, 0.28],
        ]);
        return;
      case 27: // GuardDefeatMusic
        this.playNoteSequence([
          [392.0, 0.1],
          [493.88, 0.1],
          [587.33, 0.22],
        ]);
        return;
      case 28:
      case 39: // DangerMusic / PrologueB
        this.playNoteSequence([
          [220.0, 0.14],
          [233.08, 0.14],
          [220.0, 0.14],
          [196.0, 0.28],
        ]);
        return;
      case 29: // RejoinMusic
        this.playNoteSequence([
          [261.63, 0.11],
          [329.63, 0.11],
          [392.0, 0.11],
          [523.25, 0.14],
          [659.25, 0.3],
        ]);
        return;
      case 30:
      case 41: // LifePotionMusic / FloatMusic
        this.playNoteSequence([
          [329.63, 0.09],
          [392.0, 0.09],
          [440.0, 0.09],
          [523.25, 0.09],
          [659.25, 0.22],
        ]);
        return;
      case 31: // ShortPotionMusic
        this.playNoteSequence([
          [392.0, 0.08],
          [493.88, 0.08],
          [587.33, 0.16],
        ]);
        return;
      case 32:
      case 40: // TimerMusic / PrincessMusic
        this.playNoteSequence([
          [293.66, 0.18],
          [277.18, 0.18],
          [293.66, 0.18],
          [220.0, 0.34],
        ]);
        return;
      case 33: // HeartbeatMusic
        this.playNoteSequence(
          [
            [110.0, 0.11],
            [0, 0.14],
            [110.0, 0.11],
            [0, 0.28],
            [110.0, 0.11],
            [0, 0.14],
            [110.0, 0.11],
          ],
          0.28
        );
        return;
      case 34: // EmbraceMusic
        this.playNoteSequence([
          [293.66, 0.15],
          [369.99, 0.15],
          [440.0, 0.15],
          [587.33, 0.24],
          [554.37, 0.15],
          [587.33, 0.42],
        ]);
        return;
      case 35: // JaffarMusic
        this.playNoteSequence([
          [196.0, 0.14],
          [207.65, 0.14],
          [246.94, 0.16],
          [196.0, 0.28],
        ]);
        return;
      case 36: // HeroicDeathMusic
        this.playNoteSequence([
          [392.0, 0.14],
          [349.23, 0.14],
          [329.63, 0.16],
          [293.66, 0.36],
        ]);
        return;
      case 37: // ShadowDeathMusic
        this.playNoteSequence([
          [233.08, 0.16],
          [220.0, 0.16],
          [196.0, 0.16],
          [174.61, 0.38],
        ]);
        return;
      case 23: // FlashMsg
        this.playNoteSequence(
          [
            [620, 0.04],
            [480, 0.04],
          ],
          0.16,
          effectStart
        );
        return;
      default:
        break;
    }

    const now = effectStart ?? this.ctx.currentTime + 0.002;
    const osc = this.ctx.createOscillator();
    const gain = this.ctx.createGain();
    osc.type = 'square';

    let startHz = 320;
    let endHz = 180;
    let dur = 0.075;
    let vol = 0.24;

    switch (soundId) {
      case 1: startHz = 220; endHz = 130; dur = 0.065; vol = 0.28; break;
      case 2: startHz = 160; endHz = 260; dur = 0.065; vol = 0.26; break;
      case 3: startHz = 140; endHz = 95; dur = 0.07; vol = 0.24; break;
      case 4: startHz = 190; endHz = 270; dur = 0.07; vol = 0.24; break;
      case 5: startHz = 120; endHz = 45; dur = 0.22; vol = 0.4; break;
      case 6: startHz = 280; endHz = 95; dur = 0.055; vol = 0.24; break;
      case 7: startHz = 165; endHz = 65; dur = 0.1; vol = 0.35; break;
      case 8: startHz = 1320; endHz = 560; dur = 0.11; vol = 0.32; break;
      case 9: startHz = 150; endHz = 105; dur = 0.07; vol = 0.25; break;
      case 10: startHz = 130; endHz = 42; dur = 0.24; vol = 0.42; break;
      case 11: startHz = 760; endHz = 260; dur = 0.085; vol = 0.32; break;
      case 12: startHz = 920; endHz = 210; dur = 0.11; vol = 0.35; break;
      case 13: startHz = 440; endHz = 880; dur = 0.22; vol = 0.28; break;
      case 14: startHz = 380; endHz = 140; dur = 0.14; vol = 0.28; break;
      case 18:
      case 48:
      case 49:
      case 51:
      case 52: startHz = 145; endHz = 48; dur = 0.18; vol = 0.38; break;
      case 19: startHz = 1760; endHz = 420; dur = 0.16; vol = 0.34; break;
      case 20: startHz = 150; endHz = 210; dur = 0.065; vol = 0.24; break;
      case 21: startHz = 130; endHz = 90; dur = 0.06; vol = 0.2; break;
      case 22: startHz = 520; endHz = 90; dur = 0.2; vol = 0.38; break;
      case 45: startHz = 210; endHz = 130; dur = 0.08; vol = 0.24; break;
      case 46: startHz = 840; endHz = 1420; dur = 0.12; vol = 0.26; break;
      case 47: startHz = 620; endHz = 340; dur = 0.06; vol = 0.22; break;
      case 50: startHz = 220; endHz = 90; dur = 0.09; vol = 0.26; break;
      case 53: startHz = 180; endHz = 420; dur = 0.2; vol = 0.3; break;
      case 54: startHz = 180; endHz = 110; dur = 0.18; vol = 0.24; break;
      default: startHz = 280; endHz = 160; dur = 0.075; vol = 0.24; break;
    }

    osc.frequency.setValueAtTime(startHz, now);
    osc.frequency.exponentialRampToValueAtTime(Math.max(30, endHz), now + dur);

    gain.gain.setValueAtTime(vol, now);
    gain.gain.setValueAtTime(vol * 0.85, now + dur * 0.35);
    gain.gain.exponentialRampToValueAtTime(0.001, now + dur);

    osc.connect(gain);
    gain.connect(this.master);
    osc.start(now);
    osc.stop(now + dur + 0.01);
    this.trackEffect(osc, now + dur + 0.01);
  }
}
