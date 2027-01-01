import { CURTAIN, EPILOGUE, type AppleSpeaker, type MusicPlayback } from './audio.ts';
import { INPUT_KEY_PRESS, INPUT_PAUSE } from './keyboard-input.ts';
import type { PopWasm } from './pkg/pop_wasm.js';
import type { createSceneInput } from './scene-input.ts';

// The engine marks eligible cues. The host knows which recording started.
// The same ID can occur in gameplay and in the Princess's room.
export function createGameTick(
  engine: Pick<PopWasm, 'view_mode' | 'music_wait_cue' | 'tick_music' | 'take_audio_events' |
    'epilogue_playing' | 'set_cutscene_playing' | 'paused'>,
  speaker: Pick<AppleSpeaker, 'isPlaying' | 'playEvents' | 'stopMusic' | 'pauseSong' | 'songPaused'>,
  input: Pick<ReturnType<typeof createSceneInput>, 'tick'>
) {
  let waiting: { mode: number; playback: MusicPlayback } | undefined;
  const matches = (mode: number, playback: MusicPlayback) =>
    mode === engine.view_mode() && playback.id === engine.music_wait_cue();

  return (mask: number): void => {
    if (waiting) {
      const { mode, playback } = waiting;
      const running = speaker.isPlaying(playback);
      if (!running || !matches(mode, playback)) {
        // A suspended context can resume later. Cancel only our own source.
        speaker.stopMusic(playback);
        if (mode === 3 && matches(mode, playback)) engine.set_cutscene_playing(false);
        waiting = undefined;
      } else if (mode === 4) {
        return; // PlaySongNI holds the static victory card.
      } else if (mode === 0) {
        // TOPCTRL.S ignores the return value of MUSICKEYS. A fresh key
        // releases Escape's freeze without executing a gameplay command.
        if (mask & INPUT_PAUSE) {
          speaker.pauseSong(!speaker.songPaused);
        } else if (speaker.songPaused && (mask & INPUT_KEY_PRESS)) {
          speaker.pauseSong(false);
        }
        if (!speaker.songPaused) engine.tick_music();
        return;
      }
      // PlaySong and PlaySongI still poll input and animate the room.
    }

    input.tick(mask);
    if (waiting) {
      if (matches(waiting.mode, waiting.playback)) {
        speaker.pauseSong(engine.paused());
      } else {
        // A key ended the song, skipped the cut or selected another preview.
        speaker.stopMusic(waiting.playback);
        waiting = undefined;
      }
    }
    const mode = engine.view_mode();
    const cue = engine.music_wait_cue();
    const playback = speaker.playEvents(engine.take_audio_events(), mode === 0 || mode === 3 ? cue : 0);
    if (!playback || playback.id !== cue || playback.fallback || !speaker.isPlaying(playback)) return;
    if (mode === 4 && cue !== EPILOGUE && cue !== CURTAIN) return;
    waiting = { mode, playback };
    if (mode === 3) engine.set_cutscene_playing(true);
    if (mode === 4 && cue === EPILOGUE) engine.epilogue_playing();
  };
}
