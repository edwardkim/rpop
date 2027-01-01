import './style.css';
import init, { PopWasm } from './pkg/pop_wasm.js';
import { AppleSpeaker } from './audio.ts';
import { createGameTick } from './game-tick.ts';
import { closesVersion, createKeyboardInput, INPUT_RESTART, INPUT_SHOW_TIME } from './keyboard-input.ts';
import { createGamepad } from './gamepad.ts';
import { BLACKOUT, createSceneInput, ENDING, INPUT_ACTION, INTRO } from './scene-input.ts';

// Keep the original slot so existing four-field saves are still discoverable.
const SAVE_STORAGE_KEY = 'pop_apple2_save_v1';

const TICK_MS = 1000 / 12; // Host cadence. Rust counts 725 gameplay frames per minute.
const PALACE_LEVELS = new Set([4, 5, 6, 10, 11, 14]);

interface AssetManifest {
  images: string[];
  levels: string[];
  screens?: string[];
  title?: string[];
  audio?: string[];
}

interface AtlasFrame {
  frame: { x: number; y: number; w: number; h: number };
}

interface TitleAtlas {
  img: HTMLImageElement;
  frames: Record<string, AtlasFrame>;
}

async function loadTitleAtlas(): Promise<TitleAtlas | null> {
  try {
    const jsonRes = await fetch('./assets/title/title.json');
    if (!jsonRes.ok) return null;
    const data = (await jsonRes.json()) as { frames: Record<string, AtlasFrame> };
    const img = await new Promise<HTMLImageElement>((resolve, reject) => {
      const el = new Image();
      el.onload = () => resolve(el);
      el.onerror = () => reject(new Error('Failed to load title.png'));
      el.src = './assets/title/title.png';
    });
    return { img, frames: data.frames };
  } catch {
    return null;
  }
}

async function loadAsset(path: string): Promise<Uint8Array> {
  const response = await fetch(`./assets/${path}`);
  if (!response.ok) throw new Error(`${path} (HTTP ${response.status})`);
  return new Uint8Array(await response.arrayBuffer());
}

async function loadStagedAssets(
  engine: PopWasm,
  selTable: HTMLSelectElement,
  selLevel: HTMLSelectElement,
  manifest: AssetManifest
): Promise<{ imageCounts: Map<string, number>; levelNums: number[] }> {
  const imageCounts = new Map<string, number>();
  const levels = manifest.levels.map(name => ({ name, num: Number(name.slice(5)) }))
    .sort((a, b) => a.num - b.num);
  if (!levels.some(level => level.num === 1) || !manifest.images.includes('IMG.CHTAB1')) {
    throw new Error('Missing LEVEL1 or IMG.CHTAB1');
  }

  // Parallel requests keep startup fast on Pages. Register in manifest order.
  const screens = manifest.screens ?? [];
  const [images, backgrounds, blueprints] = await Promise.all([
    Promise.all(manifest.images.map(name => loadAsset(`images/${name}`))),
    Promise.all(screens.map(name => loadAsset(`screens/${name}`).catch(err => {
      console.warn('Optional screen unavailable', name, err);
      return null;
    }))),
    Promise.all(levels.map(({ name }) => loadAsset(`levels/${name}`))),
  ]);
  manifest.images.forEach((name, i) => {
    const count = engine.load_image_table(name, images[i]);
    imageCounts.set(name, count);
    selTable.add(new Option(`${name} (${count})`, name));
  });
  backgrounds.forEach((bytes, i) => {
    if (bytes) engine.load_packed_screen(screens[i], bytes);
  });
  const levelNums = levels.map(({ num }, i) => {
    engine.load_level(num, blueprints[i]);
    const style = PALACE_LEVELS.has(num) ? 'Palace' : 'Dungeon';
    const label = num === 0 ? 'LEVEL0 — Demo' : `LEVEL${num}`;
    selLevel.add(new Option(`${label} (${style})`, String(num)));
    return num;
  });
  return { imageCounts, levelNums };
}

function drawAtlasFull(
  ctx: CanvasRenderingContext2D,
  atlas: TitleAtlas,
  key: string,
  width: number,
  height: number,
  wipeFrac = 1
): void {
  const f = atlas.frames[key]?.frame;
  if (!f || wipeFrac <= 0) return;
  const srcW = Math.max(1, Math.round(f.w * wipeFrac));
  const dstW = Math.max(1, Math.round(width * wipeFrac));
  ctx.drawImage(atlas.img, f.x, f.y, srcW, f.h, 0, 0, dstW, height);
}

function drawAtlasOverlay(
  ctx: CanvasRenderingContext2D,
  atlas: TitleAtlas,
  key: string,
  centerX320: number,
  centerY200: number,
  width: number,
  height: number
): void {
  const f = atlas.frames[key]?.frame;
  if (!f) return;
  const sx = width / 320;
  const sy = height / 200;
  const dx = Math.round((centerX320 - f.w * 0.5) * sx);
  const dy = Math.round((centerY200 - f.h * 0.5) * sy);
  const dw = Math.round(f.w * sx);
  const dh = Math.round(f.h * sy);
  ctx.drawImage(atlas.img, f.x, f.y, f.w, f.h, dx, dy, dw, dh);
}

function renderTitleAtlasFrame(
  ctx: CanvasRenderingContext2D,
  atlas: TitleAtlas,
  screenId: number,
  fadeAlpha: number,
  wipeProgress: number,
  colorMode: boolean,
  width: number,
  height: number
): void {
  ctx.imageSmoothingEnabled = false;
  ctx.fillStyle = '#000';
  ctx.fillRect(0, 0, width, height);

  const wipe = wipeProgress / 255;

  switch (screenId) {
    case 0: // CleanScreen, or the splash expanding over Prolog2
      if (wipe < 1) drawAtlasFull(ctx, atlas, 'marry_jaffar', width, height);
      drawAtlasFull(ctx, atlas, 'main_background', width, height, wipe);
      break;
    case 1: // Presents
      drawAtlasFull(ctx, atlas, 'main_background', width, height);
      drawAtlasOverlay(ctx, atlas, 'presents', 160, 129.5, width, height);
      break;
    case 2: // Author
      drawAtlasFull(ctx, atlas, 'main_background', width, height);
      drawAtlasOverlay(ctx, atlas, 'author', 157, 137, width, height);
      break;
    case 3: // MainTitle
      drawAtlasFull(ctx, atlas, 'prince', width, height);
      break;
    case 4: // Prolog1 expands over the clean page
      drawAtlasFull(ctx, atlas, 'main_background', width, height);
      drawAtlasFull(ctx, atlas, 'in_the_absence', width, height, wipe);
      break;
    case 5: // Prolog2 (`marry_jaffar`)
      drawAtlasFull(ctx, atlas, 'marry_jaffar', width, height);
      break;
    case 6: // SilentTitle uses the same instantaneous overlay as MainTitle
      drawAtlasFull(ctx, atlas, 'prince', width, height);
      break;
    case 7: // Preview only
      drawAtlasFull(ctx, atlas, 'credits', width, height);
      break;
    case 8: // Epilog (`the_tyrant`)
      drawAtlasFull(ctx, atlas, 'the_tyrant', width, height);
      break;
    case 9: // Unlettered palace
    case 10: // Curtain
      if (wipe < 1) drawAtlasFull(ctx, atlas, 'the_tyrant', width, height);
      drawAtlasFull(ctx, atlas, 'main_background', width, height, wipe);
      break;
  }

  if (fadeAlpha < 255) {
    const dim = 1 - fadeAlpha / 255;
    ctx.fillStyle = `rgba(0, 0, 0, ${dim.toFixed(3)})`;
    ctx.fillRect(0, 0, width, height);
  }

  if (!colorMode) {
    const imgData = ctx.getImageData(0, 0, width, height);
    const d = imgData.data;
    for (let i = 0; i < d.length; i += 4) {
      const lum = (d[i] * 77 + d[i + 1] * 150 + d[i + 2] * 29) >> 8;
      d[i] = Math.round(8 + (lum * 43) / 255);
      d[i + 1] = Math.round(16 + (lum * 239) / 255);
      d[i + 2] = Math.round(8 + (lum * 94) / 255);
    }
    ctx.putImageData(imgData, 0, 0);
  }
}

async function bootstrap(): Promise<void> {
  const wasm = await init();
  const engine = new PopWasm();
  const speaker = new AppleSpeaker();

  const canvas = document.getElementById('screen') as HTMLCanvasElement;
  const ctx = canvas.getContext('2d');
  if (!ctx) {
    throw new Error('Failed to acquire 2D canvas context');
  }

  const width = engine.width();
  const height = engine.height();
  canvas.width = width;
  canvas.height = height;

  const debugEl = document.getElementById('debug-info')!;
  const hintEl = document.getElementById('hint-text')!;
  const btnModeTitle = document.getElementById('btn-mode-title')!;
  const btnModePlay = document.getElementById('btn-mode-play')!;
  const btnModeCut = document.getElementById('btn-mode-cut')!;
  const btnModeRoom = document.getElementById('btn-mode-room')!;
  const btnModeSprite = document.getElementById('btn-mode-sprite')!;
  const barTitle = document.getElementById('bar-title')!;
  const barRoom = document.getElementById('bar-room')!;
  const barInput = document.getElementById('bar-input')!;
  const version = document.getElementById('version-dialog') as HTMLDialogElement;
  document.getElementById('version-port')!.textContent = `rpop ${engine.port_version()} · Rust / WASM`;
  const barCutscene = document.getElementById('bar-cutscene')!;
  const barSprite = document.getElementById('bar-sprite')!;
  const navCluster = document.getElementById('nav-cluster')!;
  const btnTitleStart = document.getElementById('btn-title-start')!;
  const btnTitleReplay = document.getElementById('btn-title-replay')!;
  const selTitleScreen = document.getElementById('sel-title-screen') as HTMLSelectElement;
  const btnNewGame = document.getElementById('btn-newgame')!;
  const btnDemo = document.getElementById('btn-demo')!;
  const btnAttract = document.getElementById('btn-attract')!;
  const btnRespawn = document.getElementById('btn-respawn')!;
  const btnSave = document.getElementById('btn-save')!;
  const btnLoad = document.getElementById('btn-load')!;
  const btnTime = document.getElementById('btn-time')!;
  const selCutscene = document.getElementById('sel-cutscene') as HTMLSelectElement;
  const btnCutReplay = document.getElementById('btn-cut-replay')!;

  const btnColor = document.getElementById('btn-color')!;
  const btnMute = document.getElementById('btn-mute')!;

  const selLevel = document.getElementById('sel-level') as HTMLSelectElement;
  const selTileset = document.getElementById('sel-tileset') as HTMLSelectElement;
  const btnRoomPrev = document.getElementById('btn-room-prev')!;
  const btnRoomNext = document.getElementById('btn-room-next')!;
  const lblRoom = document.getElementById('lbl-room')!;
  const btnNavL = document.getElementById('btn-nav-l')!;
  const btnNavR = document.getElementById('btn-nav-r')!;
  const btnNavU = document.getElementById('btn-nav-u')!;
  const btnNavD = document.getElementById('btn-nav-d')!;

  const selTable = document.getElementById('sel-table') as HTMLSelectElement;
  const selOp = document.getElementById('sel-op') as HTMLSelectElement;
  const btnPrev = document.getElementById('btn-prev')!;
  const btnNext = document.getElementById('btn-next')!;
  const lblSprite = document.getElementById('lbl-sprite')!;
  const btnMirror = document.getElementById('btn-mirror')!;
  const btnAnim = document.getElementById('btn-anim')!;
  const btnBg = document.getElementById('btn-bg')!;

  let colorMode = true;
  let mirror = false;
  let animate = false;
  let showBackdrop = true;
  let activeTable = '';
  let imageId = 1;
  const keyboard = createKeyboardInput();
  let lastUiMode = -1;
  let lastPaused = false;
  let lastSong = false;
  let lastDemo = false;
  let lastTitle = 0;

  debugEl.textContent = 'Loading Apple II images and levels…';
  const response = await fetch('./assets/manifest.json');
  if (!response.ok) throw new Error(`manifest.json (HTTP ${response.status})`);
  const manifest = (await response.json()) as AssetManifest;
  const [{ imageCounts, levelNums }, titleAtlas] = await Promise.all([
    loadStagedAssets(engine, selTable, selLevel, manifest),
    manifest.title?.includes('title.png') && manifest.title.includes('title.json')
      ? loadTitleAtlas() : null,
  ]);
  activeTable = 'IMG.CHTAB1';
  selTable.value = activeTable;
  selLevel.value = '1';

  const syncModeUI = (mode: number): void => {
    const song = mode === 0 && speaker.blockingSong;
    const paused = engine.paused() || (song && speaker.songPaused);
    const demo = mode === 0 && engine.current_level() === 0;
    const title = engine.title_sequence();
    if (mode === lastUiMode && song === lastSong && paused === lastPaused && demo === lastDemo && title === lastTitle) return;
    lastUiMode = mode;
    lastPaused = paused;
    lastSong = song;
    lastDemo = demo;
    lastTitle = title;
    keyboard.enterMode(mode, paused, demo, title, song);

    btnModeTitle.classList.toggle('active', mode === 4);
    btnModePlay.classList.toggle('active', mode === 0);
    btnModeRoom.classList.toggle('active', mode === 1);
    btnModeSprite.classList.toggle('active', mode === 2);
    btnModeCut.classList.toggle('active', mode === 3);

    barTitle.classList.toggle('hidden', mode !== 4 || title >= ENDING);
    barRoom.classList.toggle('hidden', mode !== 0 && mode !== 1);
    barInput.classList.toggle('hidden', mode !== 0);
    barCutscene.classList.toggle('hidden', mode !== 3);
    barSprite.classList.toggle('hidden', mode !== 2);
    navCluster.classList.toggle('hidden', mode !== 1);
    btnNewGame.classList.toggle('hidden', mode !== 0);
    btnDemo.classList.toggle('hidden', mode !== 0);
    btnAttract.classList.toggle('hidden', mode !== 0);
    btnRespawn.classList.toggle('hidden', mode !== 0);
    btnSave.classList.toggle('hidden', mode !== 0);
    btnLoad.classList.toggle('hidden', mode !== 0);
    btnTime.classList.toggle('hidden', mode !== 0);

    canvas.style.cursor = !paused && ((mode === 4 && title < ENDING) || mode === 3) ? 'pointer' : 'default';

    if (title === BLACKOUT) {
      hintEl.textContent = 'Press a key to return to the intro';
    } else if (title === ENDING) {
      hintEl.textContent = 'Victory · The ending plays automatically';
    } else if (title === INTRO && mode === 3 && !paused) {
      hintEl.textContent = 'Press a key or click to play · Esc Pause During Music';
    } else if (title === INTRO) {
      hintEl.textContent = paused ? 'Esc Resume Intro · Enter Start Game' : 'Press a key or click to play · Esc Pause · Ctrl-L Load';
    } else if (mode === 4) {
      hintEl.textContent =
        'Press Shift / Enter / Space or Click Screen to Start Level 1 · ←/→ Browse Intro Screens';
    } else if (song) {
      hintEl.textContent = paused ? 'Press a key to resume music' : 'Esc Pause Music · Ctrl-N Stop Music';
    } else if (paused) {
      hintEl.textContent = 'Esc Step One Frame · Space or Enter Resume';
    } else if (demo) {
      hintEl.textContent = 'Press Enter, Space or a Movement Key to Start Level 1 · Esc Pause · Ctrl-S Toggle Sound Effects';
    } else if (mode === 0) {
      hintEl.textContent =
        '←/→ or J/L Run · ↑/I Jump/Block · U/O Diag Jump · ↓/K Crouch/Sheathe · Stop near a guard to draw · Shift/Z Redraw/Strike/Step/Grab · Space Time · Esc Pause · Ctrl-G/L Save/Load';
    } else if (mode === 1) {
      hintEl.textContent = 'Arrows / WASD = Navigate Connected Rooms';
    } else if (mode === 2) {
      hintEl.textContent = 'Arrows = Move/Flip (sub-byte shift 0..6) · Shift = Next Sprite';
    } else {
      hintEl.textContent =
        '←/→ Browse in Preview · Shift / Enter / Click = Skip Cutscene';
    }
  };

  const present = (): void => {
    const mode = engine.view_mode();
    syncModeUI(mode);

    if (mode === 4 && lastTitle < ENDING) {
      const curScr = String(engine.title_screen());
      if (selTitleScreen.value !== curScr) selTitleScreen.value = curScr;
    }
    if (mode === 4 && titleAtlas && !engine.title_uses_framebuffer()) {
      renderTitleAtlasFrame(
        ctx,
        titleAtlas,
        engine.title_screen(),
        engine.title_fade_alpha(),
        engine.title_wipe_progress(),
        colorMode,
        width,
        height
      );
    } else {
      const ptr = engine.framebuffer_ptr();
      const len = engine.framebuffer_len();
      const pixels = new Uint8ClampedArray(wasm.memory.buffer, ptr, len);
      const imageData = new ImageData(pixels, width, height);
      ctx.putImageData(imageData, 0, 0);
    }

    debugEl.textContent = engine.debug_info();
    lblRoom.textContent = `Room ${engine.current_room()} / 24`;
    const curLvl = String(engine.current_level());
    if (selLevel.value !== curLvl && levelNums.includes(engine.current_level())) {
      selLevel.value = curLvl;
    }
    const curCut = String(engine.current_cutscene());
    if (selCutscene.value !== curCut) {
      selCutscene.value = curCut;
    }
    const count = engine.active_sprite_count();
    if (count > 0) {
      imageId = engine.active_image_id();
      lblSprite.textContent = `#${imageId} / ${count}`;
    }
  };

  const syncShowcase = (): void => {
    if (!activeTable) return;
    const maxId = imageCounts.get(activeTable) ?? 1;
    imageId = Math.max(1, Math.min(imageId, maxId));
    engine.configure_showcase(
      activeTable,
      imageId,
      mirror,
      Number(selOp.value),
      animate,
      showBackdrop
    );
    present();
  };

  const startPlayNow = (): void => {
    speaker.unlock();
    speaker.stopMusic();
    engine.new_game();
    speaker.playEvents(engine.take_audio_events());
    present();
  };

  const setViewMode = (mode: 0 | 1 | 2 | 3 | 4): void => {
    if (mode !== 4 && mode !== 3) {
      speaker.stopMusic();
    }
    engine.set_view_mode(mode);
    present();
  };

  const doSaveGame = (): void => {
    const saved = engine.export_save_state();
    speaker.playEvents(engine.take_audio_events());
    if (saved) {
      try {
        localStorage.setItem(SAVE_STORAGE_KEY, saved);
        debugEl.textContent = `Game Saved (Level ${engine.current_level()})`;
      } catch {
        // Ignore storage quota/privacy mode errors
      }
    } else {
      debugEl.textContent = 'Save available starting at Level 3 (original Apple II rule)';
    }
  };

  const doLoadGame = (): void => {
    try {
      const saved = localStorage.getItem(SAVE_STORAGE_KEY);
      if (saved && engine.import_save_state(saved)) {
        speaker.stopMusic();
        speaker.playEvents(engine.take_audio_events());
        present();
        return;
      }
    } catch {
      // Ignore storage errors
    }
    debugEl.textContent = 'No saved game found';
  };

  const syncAudioButton = (): void => {
    if (speaker.muted) {
      btnMute.textContent = 'Audio: OFF';
      btnMute.classList.remove('active');
    } else if (!speaker.isRunning()) {
      btnMute.textContent = 'Audio: Click to Enable';
      btnMute.classList.remove('active');
    } else if (!speaker.sfxEnabled && !speaker.musicEnabled) {
      btnMute.textContent = 'Audio: Muted';
      btnMute.classList.remove('active');
    } else if (!speaker.musicEnabled) {
      btnMute.textContent = 'Audio: SFX Only';
      btnMute.classList.add('active');
    } else if (!speaker.sfxEnabled) {
      btnMute.textContent = 'Audio: Music Only';
      btnMute.classList.add('active');
    } else {
      btnMute.textContent = speaker.hasOriginalAudio() ? 'Audio: OST ON' : 'Audio: ON';
      btnMute.classList.add('active');
    }
  };
  speaker.setStateListener(syncAudioButton);
  syncAudioButton();
  document.addEventListener('visibilitychange', () => speaker.pageVisibility(!document.hidden));
  window.addEventListener('pagehide', () => speaker.pageVisibility(false));
  window.addEventListener('pageshow', () => speaker.pageVisibility(!document.hidden));

  // Show the first frame while preparing the recording. Register game input
  // after the start gesture so the very same Enter cannot skip the intro.
  engine.start_attract_mode();
  present();
  const ready = await speaker.prepareIntro(manifest.audio);
  if (import.meta.env.MODE === 'pages' && !ready) {
    const dialog = document.querySelector<HTMLDialogElement>('#intro-dialog')!;
    await new Promise<void>(resolve => {
      dialog.oncancel = e => e.preventDefault();
      for (const button of dialog.querySelectorAll('button')) {
        button.onclick = () => {
          // Resume directly in the trusted tap, before any asynchronous work.
          speaker.setMuted(button.value === 'mute');
          dialog.close();
          resolve();
        };
      }
      dialog.showModal();
    });
  }
  speaker.playEvents(engine.take_audio_events());

  // Unlock Web Audio on the first real user gesture anywhere on the page
  const unlockOnGesture = (e?: Event): void => {
    if (e && e.target === btnMute) return;
    if (!speaker.muted && !speaker.isRunning()) {
      speaker.unlock();
    }
  };
  window.addEventListener('pointerdown', unlockOnGesture, { capture: true });
  window.addEventListener('mousedown', unlockOnGesture, { capture: true });
  window.addEventListener('touchend', unlockOnGesture, { capture: true, passive: true });
  window.addEventListener('click', unlockOnGesture, { capture: true });

  const sceneInput = createSceneInput(engine, () => {
    speaker.unlock();
    speaker.stopMusic();
  });
  const gameTick = createGameTick(engine, speaker, sceneInput);
  // Playback may end between two simulation frames. Clear the last music
  // key before sampling, or before accepting a fresh gameplay key.
  const syncSongEnd = (): void => {
    if (lastSong && !speaker.blockingSong) syncModeUI(engine.view_mode());
  };
  canvas.addEventListener('click', sceneInput.click);

  const setPressed = (id: string, pressed: boolean): void => {
    const button = document.getElementById(id)!;
    button.setAttribute('aria-pressed', String(pressed));
    button.classList.toggle('active', pressed);
  };
  const pad = createGamepad(engine, state => {
    setPressed('btn-keyboard', !state.joystick);
    setPressed('btn-gamepad', state.joystick);
    setPressed('btn-flip-x', state.flipX);
    setPressed('btn-flip-y', state.flipY);
    document.getElementById('input-status')!.textContent = state.message;
  });
  let focused = document.hasFocus();
  const shortcuts = new Map<string, () => void>([
    ['KeyG', doSaveGame],
    ['KeyL', doLoadGame],
    ['KeyA', () => {
      speaker.stopMusic();
      engine.respawn_kid();
      speaker.playEvents(engine.take_audio_events());
      present();
    }],
    ['KeyR', () => {
      speaker.stopMusic();
      engine.start_attract_mode();
      speaker.playEvents(engine.take_audio_events());
      present();
    }],
    ['KeyS', () => speaker.toggleSfx()],
    ['KeyN', () => speaker.toggleMusic()],
  ]);

  // Keep the on-screen alternatives on the very same command path, including
  // the pause, music and demo rules. Some browsers reserve Ctrl+J or Ctrl+K.
  const playerCommands: [string, string, () => void][] = [
    ['KeyK', 'btn-keyboard', pad.keyboard],
    ['KeyJ', 'btn-gamepad', pad.center],
    ['KeyX', 'btn-flip-x', pad.flipX],
    ['KeyY', 'btn-flip-y', pad.flipY],
    ['KeyV', 'btn-version', () => version.showModal()],
  ];
  for (const [code, id, command] of playerCommands) {
    const run = () => {
      command();
      if (code !== 'KeyV') speaker.playControlTone();
    };
    shortcuts.set(code, run);
    document.getElementById(id)!.addEventListener('click', () => {
      syncSongEnd();
      keyboard.shortcut(code, run);
    });
  }

  window.addEventListener('keydown', (e) => {
    if (version.open) {
      // DISPVERSION consumes the key before normal shortcut handling.
      e.preventDefault();
      if (!e.isComposing && closesVersion(e)) version.close();
      return;
    }
    if (e.target instanceof HTMLAnchorElement && e.key === 'Enter') return;
    if (document.activeElement instanceof HTMLSelectElement || e.isComposing || e.altKey || e.metaKey) return;
    unlockOnGesture();
    syncSongEnd();

    // Original Apple II Ctrl shortcuts (`SPECIALK.S:92-104`)
    if (e.ctrlKey) {
      const run = shortcuts.get(e.code);
      if (!run) return;
      e.preventDefault();
      if (!e.repeat) keyboard.shortcut(e.code, run);
      return;
    }

    if (sceneInput.keyDown(e)) return;
    const flag = keyboard.keyDown(e);
    if (flag !== 0) {
      if (e.code !== 'Tab') e.preventDefault();
      if (
        ((engine.view_mode() === 4 && lastTitle < ENDING) || engine.view_mode() === 3) &&
        (flag & (INPUT_ACTION | INPUT_RESTART | INPUT_SHOW_TIME)) !== 0
      ) {
        speaker.stopMusic();
      }
    }
  });

  window.addEventListener('keyup', (e) => {
    if (keyboard.keyUp(e.code)) e.preventDefault();
  });

  window.addEventListener('blur', () => {
    focused = false;
    keyboard.blur();
    sceneInput.cancel();
    engine.set_input(0);
  });
  window.addEventListener('focus', () => { focused = true; });

  btnModeTitle.addEventListener('click', () => {
    speaker.unlock();
    speaker.stopMusic();
    engine.start_attract_mode();
    speaker.playEvents(engine.take_audio_events());
    present();
  });
  btnModePlay.addEventListener('click', () => {
    if (engine.view_mode() === 4) {
      startPlayNow();
    } else {
      setViewMode(0);
    }
  });
  btnModeRoom.addEventListener('click', () => setViewMode(1));
  btnModeSprite.addEventListener('click', () => {
    syncShowcase();
    setViewMode(2);
  });
  btnModeCut.addEventListener('click', () => {
    speaker.unlock();
    speaker.stopMusic();
    engine.select_cutscene(Number(selCutscene.value));
    speaker.playEvents(engine.take_audio_events());
    present();
  });

  btnTitleStart.addEventListener('click', () => startPlayNow());
  btnTitleReplay.addEventListener('click', () => {
    speaker.unlock();
    speaker.stopMusic();
    engine.start_attract_mode();
    speaker.playEvents(engine.take_audio_events());
    present();
  });
  selTitleScreen.addEventListener('change', () => {
    speaker.unlock();
    speaker.stopMusic();
    engine.select_title_screen(Number(selTitleScreen.value));
    speaker.playEvents(engine.take_audio_events());
    present();
    selTitleScreen.blur();
  });

  selCutscene.addEventListener('change', () => {
    speaker.unlock();
    speaker.stopMusic();
    engine.select_cutscene(Number(selCutscene.value));
    speaker.playEvents(engine.take_audio_events());
    present();
    selCutscene.blur();
  });

  btnCutReplay.addEventListener('click', () => {
    speaker.unlock();
    speaker.stopMusic();
    engine.select_cutscene(Number(selCutscene.value));
    speaker.playEvents(engine.take_audio_events());
    present();
  });

  btnNewGame.addEventListener('click', () => startPlayNow());

  btnDemo.addEventListener('click', () => {
    speaker.unlock();
    speaker.stopMusic();
    engine.start_demo();
    speaker.playEvents(engine.take_audio_events());
    present();
  });

  btnAttract.addEventListener('click', () => {
    speaker.unlock();
    speaker.stopMusic();
    engine.start_attract_mode();
    speaker.playEvents(engine.take_audio_events());
    present();
  });

  btnSave.addEventListener('click', () => {
    speaker.unlock();
    doSaveGame();
  });

  btnLoad.addEventListener('click', () => {
    speaker.unlock();
    doLoadGame();
  });

  btnRespawn.addEventListener('click', () => {
    speaker.unlock();
    speaker.stopMusic();
    engine.respawn_kid();
    speaker.playEvents(engine.take_audio_events());
    present();
  });

  btnTime.addEventListener('click', () => {
    engine.show_time_banner();
    present();
  });

  selLevel.addEventListener('change', () => {
    speaker.unlock();
    speaker.stopMusic();
    engine.select_level(Number(selLevel.value));
    speaker.playEvents(engine.take_audio_events());
    present();
    selLevel.blur();
  });

  selTileset.addEventListener('change', () => {
    engine.set_tileset_override(Number(selTileset.value));
    present();
    selTileset.blur();
  });

  btnRoomPrev.addEventListener('click', () => {
    const cur = engine.current_room();
    engine.select_room(cur <= 1 ? 24 : cur - 1);
    present();
  });

  btnRoomNext.addEventListener('click', () => {
    const cur = engine.current_room();
    engine.select_room(cur >= 24 ? 1 : cur + 1);
    present();
  });

  btnNavL.addEventListener('click', () => {
    speaker.unlock();
    engine.step_room(0);
    speaker.playEvents(engine.take_audio_events());
    present();
  });
  btnNavR.addEventListener('click', () => {
    speaker.unlock();
    engine.step_room(1);
    speaker.playEvents(engine.take_audio_events());
    present();
  });
  btnNavU.addEventListener('click', () => {
    speaker.unlock();
    engine.step_room(2);
    speaker.playEvents(engine.take_audio_events());
    present();
  });
  btnNavD.addEventListener('click', () => {
    speaker.unlock();
    engine.step_room(3);
    speaker.playEvents(engine.take_audio_events());
    present();
  });

  selTable.addEventListener('change', () => {
    activeTable = selTable.value;
    imageId = 1;
    syncShowcase();
    selTable.blur();
  });

  selOp.addEventListener('change', () => {
    syncShowcase();
    selOp.blur();
  });

  btnPrev.addEventListener('click', () => {
    const maxId = imageCounts.get(activeTable) ?? 1;
    imageId = imageId <= 1 ? maxId : imageId - 1;
    syncShowcase();
  });

  btnNext.addEventListener('click', () => {
    const maxId = imageCounts.get(activeTable) ?? 1;
    imageId = imageId >= maxId ? 1 : imageId + 1;
    syncShowcase();
  });

  btnMirror.addEventListener('click', () => {
    mirror = !mirror;
    btnMirror.classList.toggle('active', mirror);
    btnMirror.textContent = mirror ? 'Mirror: ON' : 'Mirror: OFF';
    syncShowcase();
  });

  btnAnim.addEventListener('click', () => {
    animate = !animate;
    btnAnim.classList.toggle('active', animate);
    btnAnim.textContent = animate ? 'Anim: ON' : 'Anim: OFF';
    syncShowcase();
  });

  btnBg.addEventListener('click', () => {
    showBackdrop = !showBackdrop;
    btnBg.classList.toggle('active', showBackdrop);
    btnBg.textContent = showBackdrop ? 'Backdrop: ON' : 'Backdrop: OFF';
    syncShowcase();
  });

  btnColor.addEventListener('click', () => {
    colorMode = !colorMode;
    engine.set_color_mode(colorMode);
    btnColor.classList.toggle('active', colorMode);
    btnColor.textContent = colorMode ? 'Color NTSC' : 'Mono Green';
    present();
  });

  btnMute.addEventListener('click', () => {
    if (!speaker.muted && !speaker.isRunning()) {
      // First click enables/unlocks Web Audio instead of muting it
      speaker.unlock();
      speaker.playUnlockBeep();
    } else {
      speaker.setMuted(!speaker.muted);
      if (!speaker.muted) {
        speaker.playUnlockBeep();
      }
    }
    syncAudioButton();
  });

  let lastTime = performance.now();
  let accumulator = 0;
  const nextFrameMs = () => engine.view_mode() === 3 ? engine.cutscene_frame_ms() : TICK_MS;

  const loop = (now: number): void => {
    const dt = Math.min(now - lastTime, 100);
    lastTime = now;
    if (version.open) {
      // MISC.S DISPVERSION waits on the text page inside the current frame.
      requestAnimationFrame(loop);
      return;
    }
    accumulator += dt;

    let ticked = false;
    let interval = nextFrameMs();
    while (accumulator >= interval) {
      // Sample even during music so short presses cannot pile up.
      syncSongEnd();
      gameTick(pad.sample(keyboard.sample(), focused));
      accumulator -= interval;
      interval = nextFrameMs();
      ticked = true;
    }

    // SUBS.S flashon/flashoff surrounds FrameAdv. Split each lightning
    // frame in two for presentation without stepping the animation twice.
    if (ticked || (engine.view_mode() === 3 && accumulator >= interval / 2 &&
        engine.finish_cutscene_flash())) {
      present();
    }
    requestAnimationFrame(loop);
  };

  requestAnimationFrame(loop);
}

bootstrap().catch((err) => {
  const debugEl = document.getElementById('debug-info');
  if (debugEl) {
    debugEl.textContent = `Game loading failed · ${String(err)} · Reload to retry`;
  }
  console.error(err);
});
