//! Character animation tables (`FRAMEDEF.S`, `SEQDATA.S`, `SEQTABLE.S`).

pub mod framedef;
pub mod seqtable;

pub use framedef::{FrameDef, SwordDef, get_frame_def};
pub use seqtable::{SEQ_BYTES, seq_entrypoint};

use crate::audio::{AudioQueue, SoundId};

/// COLL.S:1115–1134. Both characters use TAP, including the silent alert (0).
pub(crate) fn apply_tap(tap: u8, audio: &mut AudioQueue) -> bool {
    match tap {
        0 => {}
        1 => audio.push(SoundId::Footstep),
        2 => audio.push(SoundId::BumpWall),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::seqtable::*;
    use super::*;

    #[test]
    fn sequence_entrypoints_and_frames_are_valid() {
        for seq_id in 1..=114u8 {
            let off = seq_entrypoint(seq_id).expect("valid entrypoint");
            assert!(
                usize::from(off) < SEQ_BYTES.len(),
                "seq {seq_id} offset {off} out of bounds"
            );
        }

        // Verify `stand` sequence emits act(0), frame 15 (stand)
        let stand_off = usize::from(seq_entrypoint(SEQ_STAND).unwrap());
        assert_eq!(SEQ_BYTES[stand_off], OP_ACT);
        assert_eq!(SEQ_BYTES[stand_off + 1], 0);
        assert_eq!(SEQ_BYTES[stand_off + 2], 15);
        assert_eq!(SEQ_BYTES[stand_off + 3], OP_GOTO);

        let stand_frame = get_frame_def(0, 15);
        assert_eq!(stand_frame.decode_image(), (0, 0x0F)); // IMG.CHTAB1 #15
        assert!(stand_frame.has_floor_check());
    }
}
