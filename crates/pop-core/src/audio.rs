//! Audio event queue corresponding to `SOUND.S` and `SOUNDNAMES.S`.
//!
//! The original Apple II drives a 1-bit speaker (`$C030`). `pop-core` emits
//! sound effect and music cue IDs. The Web Audio host checks actual
//! playback. Gameplay songs require both sound and music to be enabled.

/// Sound effect & music cue identifiers mirroring `SOUNDNAMES.S`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SoundId {
    PlateDown = 1,
    PlateUp = 2,
    GateDown = 3,
    GateUp = 4,
    GateSlam = 5,
    Footstep = 6,
    BumpWall = 7,
    SwordClash = 8,
    LooseFloorShake = 9,
    LooseFloorCrash = 10,
    SpikeOut = 11,
    ChopperSlice = 12,
    PotionDrink = 13,
    Splash = 14,
    LevelFanfare = 15,
    VictoryFanfare = 16,
    DeathTune = 17,

    // Distinct Apple II SFX (`SOUNDNAMES.S:6-25`)
    Splat = 18,
    MirrorCrack = 19,
    RaisingExit = 20,
    LoweringGate = 21,
    Impaled = 22,
    FlashMsg = 23,

    // Distinct Apple II Music Cues (`SOUNDNAMES.S:30-54`)
    SwordPickupMusic = 24,
    ExitOpenMusic = 25,
    UpstairsMusic = 26,
    GuardDefeatMusic = 27,
    DangerMusic = 28,
    RejoinMusic = 29,
    LifePotionMusic = 30,
    ShortPotionMusic = 31,
    TimerMusic = 32,
    HeartbeatMusic = 33,
    EmbraceMusic = 34,
    JaffarMusic = 35,
    HeroicDeathMusic = 36,
    ShadowDeathMusic = 37,

    // Additional Title/Cutscene/Gameplay Music Cues (Francis Mechner OST)
    PrologueAMusic = 38,
    PrologueBMusic = 39,
    PrincessMusic = 40,
    FloatMusic = 41,
    TragicEndMusic = 42,
    JaffarDeadMusic = 43,
    EpilogueMusic = 44,

    // Additional Distinct SFX Cues (Tom Rettig SFX)
    GrabLedge = 45,
    DrawSword = 46,
    SwordSwing = 47,
    GuardHurt = 48,
    KidHurt = 49,
    MediumLand = 50,
    HardLand = 51,
    Chomped = 52,
    SkelAlive = 53,
    PrincessDoorOpen = 54,
    /// MASTER.S s_Curtain. Only an optional local recording can play this cue.
    CurtainMusic = 55,
    // PlayCut0 requests these separately from the gameplay timer and effects.
    BuildupMusic = 56,
    MagicMusic = 57,
    StartTimerMusic = 58,
}

impl SoundId {
    /// Returns `true` for music cues (`Ctrl-N`), `false` for sound effects (`Ctrl-S`).
    pub const fn is_music(id: u8) -> bool {
        matches!(id, 15..=17 | 24..=44 | 55..=58)
    }
}

const MAX_EFFECTS: usize = 0x20; // GAMEEQ.S:50 maxsfx

/// Completed frames remain in playback order until the host drains them.
/// Only the suffix starting at `ready` is the current frame's sound table.
/// A pending SongCue/SongCount occupies neither region.
#[derive(Debug, Default, Clone)]
pub struct AudioQueue {
    events: Vec<u8>,
    ready: usize,
    song: Option<(SoundId, u8)>,
}

impl AudioQueue {
    pub const fn new() -> Self {
        Self {
            events: Vec::new(),
            ready: 0,
            song: None,
        }
    }

    /// SPECIALK.S:992–1004 accepts the first 32 requests, including repeats.
    pub fn push(&mut self, sound: SoundId) {
        // SUBS.S:680 uses PlaySongI even though the door uses an effects recording.
        if SoundId::is_music(sound as u8) || sound == SoundId::PrincessDoorOpen {
            self.playback();
            self.play_direct(sound);
        } else if self.events.len() - self.ready < MAX_EFFECTS {
            self.events.push(sound as u8);
        }
    }

    /// SOUND.S:100–118 reads soundtable from the last entry back to the first.
    pub(crate) fn playback(&mut self) {
        self.events[self.ready..].reverse();
        self.ready = self.events.len();
    }

    /// Insert an immediate event without releasing effects reserved for
    /// the next frame, e.g. a save error between STARTKID and PLAYBACK.
    pub(crate) fn play_direct(&mut self, sound: SoundId) {
        self.events.insert(self.ready, sound as u8);
        self.ready += 1;
    }

    /// ZEROSOUND on an interrupted frame cannot erase a completed frame.
    pub(crate) fn clear_effects(&mut self) {
        self.events.truncate(self.ready);
    }

    /// SPECIALK.S:1332–1335. A later request replaces the earlier one.
    pub(crate) fn cue_song(&mut self, song: SoundId, attempts: u8) {
        self.song = Some((song, attempts));
    }

    pub(crate) fn song_pending(&self) -> bool {
        self.song.is_some()
    }

    pub(crate) fn clear_song(&mut self) {
        self.song = None;
    }

    /// TOPCTRL.S:300–306 preserves only an outstanding danger warning.
    pub(crate) fn restart(&mut self) {
        self.clear_effects();
        self.song = self.song.filter(|&(id, _)| id == SoundId::DangerMusic);
    }

    /// TOPCTRL.S:1393–1403 tests zero *before* decrementing. The last
    /// failed attempt still blocks CtrlPlayer and Alert until the next poll.
    pub(crate) fn poll_song(&mut self, ready: bool) -> Option<SoundId> {
        let (id, attempts) = self.song.take()?;
        let remaining = attempts.checked_sub(1)?;
        if ready {
            self.push(id);
            Some(id)
        } else {
            self.song = Some((id, remaining));
            None
        }
    }

    /// Standalone callers can drain a single frame without an Engine tick.
    pub fn drain_bytes(&mut self) -> Vec<u8> {
        self.playback();
        self.drain_completed()
    }

    pub(crate) fn drain_completed(&mut self) -> Vec<u8> {
        let ready = core::mem::take(&mut self.ready);
        if ready == self.events.len() {
            core::mem::take(&mut self.events)
        } else {
            // STARTKID may have added effects for the next gameplay tick.
            self.events.drain(..ready).collect()
        }
    }
}
