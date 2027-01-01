import type { PopWasm } from './pkg/pop_wasm.js';

export const INPUT_ACTION = 1 << 4;

// Keep these values in sync with PopWasm.title_sequence().
export const INTRO = 1;
export const ENDING = 2;
export const BLACKOUT = 3;

// Enter and canvas clicks have no persistent key state. Keep them until the
// next simulation tick so even a press shorter than one frame reaches Rust.
export function createSceneInput(
  engine: Pick<PopWasm, 'view_mode' | 'set_input' | 'tick' | 'title_sequence' | 'paused'>,
  onActivate: () => void
) {
  let pendingMode: number | undefined;
  let actionWasDown = false;

  const activate = (): boolean => {
    const mode = engine.view_mode();
    if (mode !== 3 && mode !== 4) return false;
    // Both the intro freeze and blackout wait for an actual keyboard strobe.
    if ((mode === 4 && engine.title_sequence() >= ENDING) || engine.paused()) return false;
    if (pendingMode !== mode) {
      pendingMode = mode;
      onActivate();
    }
    return true;
  };

  return {
    click: activate,
    keyDown(event: Pick<KeyboardEvent, 'code' | 'repeat' | 'preventDefault'>): boolean {
      if (event.code !== 'Enter') return false;
      if (!event.repeat && !activate()) return false;
      event.preventDefault();
      return true;
    },
    cancel(): void {
      pendingMode = undefined;
    },
    tick(held: number): void {
      let mask = held;
      if (pendingMode !== undefined) {
        if (pendingMode !== engine.view_mode()) {
          pendingMode = undefined;
        } else if (actionWasDown) {
          // The engine detects a rising edge. Shift may still be held from play.
          mask &= ~INPUT_ACTION;
        } else {
          mask |= INPUT_ACTION;
          pendingMode = undefined;
        }
      }
      actionWasDown = (mask & INPUT_ACTION) !== 0;
      engine.set_input(mask);
      engine.tick();
    },
  };
}
