import { BLACKOUT, ENDING, INPUT_ACTION, INTRO } from './scene-input.ts';

const LEFT = 1 << 0;
const RIGHT = 1 << 1;
const UP = 1 << 2;
const DOWN = 1 << 3;
const DIRECTIONS = LEFT | RIGHT | UP | DOWN;
export const INPUT_RESTART = 1 << 5;
export const INPUT_PAUSE = 1 << 6;
export const INPUT_SHOW_TIME = 1 << 7;
export const INPUT_KEY_PRESS = 1 << 8;

const bindings = new Map<string, number>([
  ['ArrowLeft', LEFT], ['KeyA', LEFT], ['KeyJ', LEFT],
  ['ArrowRight', RIGHT], ['KeyD', RIGHT], ['KeyL', RIGHT],
  ['ArrowUp', UP], ['KeyW', UP], ['KeyI', UP],
  ['ArrowDown', DOWN], ['KeyS', DOWN], ['KeyK', DOWN],
  ['KeyU', UP | LEFT], ['KeyO', UP | RIGHT],
  ['ShiftLeft', INPUT_ACTION], ['ShiftRight', INPUT_ACTION], ['KeyZ', INPUT_ACTION],
  ['KeyR', INPUT_RESTART], ['Space', INPUT_SHOW_TIME], ['Escape', INPUT_PAUSE],
]);

const otherKeys = new Set(['Enter', 'NumpadEnter', 'Backspace', 'Delete', 'Tab']);
const playCommands = new Set(['KeyK', 'KeyJ', 'KeyX', 'KeyY', 'KeyV']);

// DISPVERSION polls the keyboard strobe. A modifier or a held key is
// not a new character and a joystick button does not close the page.
export function closesVersion({ code, key, repeat }: Pick<KeyboardEvent, 'code' | 'key' | 'repeat'>): boolean {
  return !repeat && (key.length === 1 || code === 'Escape' || code.startsWith('Arrow') || otherKeys.has(code));
}

export function createKeyboardInput() {
  const held = new Map<string, number>();
  let playing = false;
  let cutscene = false;
  let paused = false;
  let demo = false;
  let song = false;
  let title = 0;
  let pending = 0;
  let strobe = 0;

  return {
    enterMode(mode: number, isPaused = false, isDemo = false, titleSequence = 0, playingSong = false): void {
      playing = mode === 0;
      song = playing && playingSong;
      cutscene = mode === 3;
      title = mode === 4 || cutscene ? titleSequence : 0;
      paused = (playing || title === INTRO) && isPaused;
      demo = playing && isDemo;
      pending = 0;
      strobe = 0;
    },
    // SPECIALK.S LegitKeys precedes DEMOKEYS. Ctrl+A and Ctrl+R leave
    // the main loop directly, while Ctrl+S is explicitly exempt.
    shortcut(code: string, run: () => void): void {
      if (song) {
        if (code === 'KeyS' || code === 'KeyN') run();
        else strobe = INPUT_KEY_PRESS;
        return;
      }
      if (title >= ENDING) {
        // PlaySongNI ignores commands. A fresh key after blackout returns
        // to the intro, without running the command it normally triggers.
        if (title === BLACKOUT) strobe = INPUT_KEY_PRESS;
        return;
      }
      if (!playing && playCommands.has(code)) {
        if (title === INTRO || cutscene) strobe = INPUT_KEY_PRESS;
        return;
      }
      if (title === INTRO) {
        if (code === 'KeyA' || code === 'KeyG') {
          strobe = INPUT_KEY_PRESS;
        } else {
          if (paused && (code === 'KeyS' || code === 'KeyN')) {
            strobe = INPUT_KEY_PRESS | INPUT_PAUSE;
          }
          run();
        }
        return;
      }
      if (paused || (demo && code === 'KeyL')) {
        strobe = INPUT_KEY_PRESS;
        return;
      }
      run();
      if (demo && (code === 'KeyN' || code === 'KeyG' || playCommands.has(code))) strobe = INPUT_KEY_PRESS;
    },
    keyDown({ code, key, repeat }: Pick<KeyboardEvent, 'code' | 'repeat'> & { key?: string }): number {
      let flag = bindings.get(code) ?? 0;
      const capture = paused || song || demo || title !== 0 ||
        (cutscene && (!flag || flag === INPUT_PAUSE));
      // Shift is the sampled button. Z also generates a keyboard character.
      if (capture && (code === 'KeyZ' || !flag)) {
        if (key?.length === 1 || /^(Key[A-Z]|Digit\d)$/.test(code) || otherKeys.has(code)) {
          flag = INPUT_KEY_PRESS;
        }
      }
      if (flag && !repeat) {
        // Keep a short Escape tap even in normal play. During a keyboard
        // wait or demo, one fresh key can matter even if its mask is unchanged.
        if ((playing && flag === INPUT_PAUSE) || (capture && flag !== INPUT_ACTION)) {
          strobe = INPUT_KEY_PRESS | flag;
          if (flag & DIRECTIONS) held.set(code, flag);
          return flag;
        }
        held.set(code, flag);
        // SPECIALK.S KREAD sees the last fresh direction even after release.
        // GRAFIX.S BREAD samples the current action button separately.
        if (playing && (flag & DIRECTIONS)) pending = flag;
      }
      return flag;
    },
    keyUp(code: string): boolean {
      held.delete(code);
      return bindings.has(code);
    },
    blur(): void {
      held.clear();
      pending = 0;
      strobe = 0;
    },
    sample(): number {
      let mask = 0;
      for (const flag of held.values()) mask |= flag;
      // A brief reversal wins for one tick. Keep held keys on the other axis.
      const tap = pending & ~mask;
      pending = 0;
      if (tap & (LEFT | RIGHT)) mask &= ~(LEFT | RIGHT);
      if (tap & (UP | DOWN)) mask &= ~(UP | DOWN);
      mask |= strobe;
      strobe = 0;
      return mask | tap;
    },
  };
}
