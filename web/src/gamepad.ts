import type { PopWasm } from './pkg/pop_wasm.js';
import { INPUT_ACTION } from './scene-input.ts';

type Controller = Pick<PopWasm, 'center_joystick' | 'select_keyboard' |
  'set_joystick_axes' | 'flip_joystick_x' | 'flip_joystick_y'>;
type Pad = Pick<Gamepad, 'index' | 'id' | 'connected' | 'axes' | 'buttons'>;

export interface ControllerStatus {
  joystick: boolean;
  flipX: boolean;
  flipY: boolean;
  message: string;
}

// PREAD counts about 0..70. Rust applies the two dead zones and reversals.
function paddle(axis: number): number {
  return Math.round((Math.min(1, Math.max(-1, axis)) + 1) * 35);
}

function available(pad: Pad | null | undefined): pad is Pad {
  return !!pad?.connected && Number.isFinite(pad.axes[0]) && Number.isFinite(pad.axes[1]);
}

export function createGamepad(
  engine: Controller,
  notify: (status: ControllerStatus) => void,
  read: () => readonly (Pad | null)[] = () => navigator.getGamepads()
) {
  let selected: { index: number; id: string; x: number; y: number } | undefined;
  let flipX = false;
  let flipY = false;
  let message = '';

  function pads() {
    try {
      return read();
    } catch {
      // The API may be absent or blocked by the embedding page.
      return [];
    }
  }

  function update() {
    notify({ joystick: !!selected, flipX, flipY, message });
  }

  function keyboard(reason = '') {
    selected = undefined;
    engine.select_keyboard();
    message = reason;
    update();
  }

  function center(boot = false) {
    const pad = pads().find(available);
    flipX = flipY = false;
    if (!pad) {
      engine.center_joystick(128, 128);
      selected = undefined;
      message = boot ? '' : 'No gamepad detected. Press a pad button and try again.';
    } else {
      const x = paddle(pad.axes[0]);
      const y = paddle(pad.axes[1]);
      selected = { index: pad.index, id: pad.id, x, y };
      engine.center_joystick(x, y);
      message = `Pad ${pad.index + 1} · Center ${x}, ${y}`;
    }
    update();
  }

  // TOPCTRL.S INITSYSTEM calls SETCENTER once. A later connection
  // doesn't change the chosen device until the player selects it.
  center(true);

  return {
    center: () => center(),
    keyboard: () => keyboard(),
    flipX() {
      flipX = engine.flip_joystick_x();
      update();
    },
    flipY() {
      flipY = engine.flip_joystick_y();
      update();
    },
    sample(mask: number, focused = true): number {
      if (!focused) {
        if (selected) engine.set_joystick_axes(selected.x, selected.y);
        return mask;
      }
      const devices = pads();
      const pad = selected ? devices[selected.index] : devices.find(available);
      if (selected) {
        if (!available(pad) || pad.id !== selected.id) {
          keyboard('Gamepad disconnected. Using keyboard.');
          return mask;
        }
        engine.set_joystick_axes(paddle(pad.axes[0]), paddle(pad.axes[1]));
      }
      // GRAFIX.S BREAD and GETSELECT use either action button even
      // when the keyboard supplies the directions.
      return pad?.buttons[0]?.pressed || pad?.buttons[1]?.pressed ? mask | INPUT_ACTION : mask;
    },
  };
}
