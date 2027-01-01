//! Render image lists and `DRAWALL` pipeline ported from `GRAFIX.S`.

use crate::video::{
    BlitParams, ClipRect, HgrPage, HiresOp, ImageTable, PeelBuffer, Sprite, fastblack, fastlay,
    fastmask, lay,
};

/// Resolves a coded background image byte (`setbgimg` in `GRAFIX.S`):
/// - Bit 7 == 0 -> `bgtable1` (`IMG.BGTAB1.*`), 1-based ID = `coded & 0x7F`
/// - Bit 7 == 1 -> `bgtable2` (`IMG.BGTAB2.*`), 1-based ID = `coded & 0x7F`
#[inline]
pub fn resolve_bg_sprite<'a>(
    coded_id: u8,
    bg1: &'a ImageTable,
    bg2: &'a ImageTable,
) -> Option<&'a Sprite> {
    let id = coded_id & 0x7F;
    if id == 0 {
        return None;
    }
    if (coded_id & 0x80) == 0 {
        bg1.get(id)
    } else {
        bg2.get(id)
    }
}

/// Entry in `bg` (`ADDBACK`) or `fg` (`ADDFORE`) draw lists.
#[derive(Debug, Clone, Copy)]
pub struct BgCmd {
    pub xco: u8,
    pub yco: u8,
    pub coded_img: u8,
    pub op: HiresOp,
}

/// Entry in `wipe` (`ADDWIPE`) list.
#[derive(Debug, Clone, Copy)]
pub struct WipeCmd {
    pub xco: u8,
    pub yco: u8,
    pub width: u8,
    pub height: u8,
    pub color: u8,
}

/// How a `mid` entry should be drawn (`midTYP` low 7 bits in `GRAFIX.S`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidDrawKind {
    Fastlay,
    Lay,
    LayWithSave,
}

/// Source table for a `mid` list entry (`midTYP` bit 7 in `GRAFIX.S`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidTable {
    BgCoded,
    Char(u8),
}

/// Entry in `mid` (`ADDMID` / `ADDMIDEZ` / `ADDMIDEZO`) draw list.
#[derive(Debug, Clone, Copy)]
pub struct MidCmd {
    pub xco: i16,
    pub offset: u8,
    pub yco: i16,
    pub image: u8,
    pub table: MidTable,
    pub op: HiresOp,
    pub mirror: bool,
    pub kind: MidDrawKind,
    pub clip: ClipRect,
}

/// All per-frame image lists (`imlists` in `EQ.S` / `GRAFIX.S`).
#[derive(Debug, Default, Clone)]
pub struct DrawLists {
    pub gen_cls: bool,
    pub wipes: Vec<WipeCmd>,
    pub back: Vec<BgCmd>,
    pub mid: Vec<MidCmd>,
    pub fore: Vec<BgCmd>,
    pub(super) objects: super::order::ObjectList,
}

impl DrawLists {
    pub fn new() -> Self {
        Self {
            gen_cls: false,
            wipes: Vec::with_capacity(20),
            back: Vec::with_capacity(200),
            mid: Vec::with_capacity(46),
            fore: Vec::with_capacity(100),
            objects: Default::default(),
        }
    }

    pub fn clear(&mut self) {
        self.gen_cls = false;
        self.wipes.clear();
        self.back.clear();
        self.mid.clear();
        self.fore.clear();
        self.objects.clear();
    }

    pub fn add_back(&mut self, xco: u8, yco: u8, coded_img: u8, op: HiresOp) {
        if yco < 192 && (coded_img & 0x7F) != 0 {
            self.back.push(BgCmd {
                xco,
                yco,
                coded_img,
                op,
            });
        }
    }

    pub fn add_fore(&mut self, xco: u8, yco: u8, coded_img: u8, op: HiresOp) {
        if yco < 192 && (coded_img & 0x7F) != 0 {
            self.fore.push(BgCmd {
                xco,
                yco,
                coded_img,
                op,
            });
        }
    }

    pub fn add_wipe(&mut self, xco: u8, yco: u8, width: u8, height: u8, color: u8) {
        self.wipes.push(WipeCmd {
            xco,
            yco,
            width,
            height,
            color,
        });
    }

    pub fn add_mid_bg_lay(&mut self, xco: i16, offset: u8, yco: i16, coded_img: u8, op: HiresOp) {
        if (0..192).contains(&yco) && (coded_img & 0x7F) != 0 {
            self.mid.push(MidCmd {
                xco,
                offset,
                yco,
                image: coded_img,
                table: MidTable::BgCoded,
                op,
                mirror: false,
                kind: MidDrawKind::Lay,
                clip: ClipRect::FULL_SCREEN,
            });
        }
    }

    /// Executes `DRAWALL` (`GRAFIX.S` lines 484-506) onto `page`.
    pub fn draw_all(
        &self,
        page: &mut HgrPage,
        peel: &mut PeelBuffer,
        bg1: &ImageTable,
        bg2: &ImageTable,
        ch_tables: &[Option<&ImageTable>],
    ) {
        if self.gen_cls {
            page.clear(0x80); // black2 (`CLS`)
        }

        // 1. DRAWWIPE
        for w in &self.wipes {
            fastblack(
                page,
                usize::from(w.xco),
                usize::from(w.yco),
                usize::from(w.width),
                usize::from(w.height),
                w.color,
            );
        }

        // 2. DRAWBACK (`fastlay`)
        for cmd in &self.back {
            if let Some(sp) = resolve_bg_sprite(cmd.coded_img, bg1, bg2) {
                fastlay(page, sp, usize::from(cmd.xco), usize::from(cmd.yco), cmd.op);
            }
        }

        // 3. DRAWMID
        for cmd in &self.mid {
            let sprite = match cmd.table {
                MidTable::BgCoded => resolve_bg_sprite(cmd.image, bg1, bg2),
                MidTable::Char(idx) => ch_tables
                    .get(usize::from(idx))
                    .and_then(|opt| *opt)
                    .and_then(|tbl| tbl.get(cmd.image)),
            };
            let Some(sp) = sprite else { continue };

            match cmd.kind {
                MidDrawKind::Fastlay => {
                    if cmd.xco >= 0 && cmd.yco >= 0 {
                        fastlay(page, sp, cmd.xco as usize, cmd.yco as usize, cmd.op);
                    }
                }
                MidDrawKind::Lay => {
                    let params = BlitParams::new(cmd.xco, cmd.yco, cmd.offset, cmd.op)
                        .mirrored(cmd.mirror)
                        .with_clip(cmd.clip);
                    lay(page, sp, params);
                }
                MidDrawKind::LayWithSave => {
                    let params = BlitParams::new(cmd.xco, cmd.yco, cmd.offset, cmd.op)
                        .mirrored(cmd.mirror)
                        .with_clip(cmd.clip);
                    peel.layrsave(page, sp, params);
                    lay(page, sp, params);
                }
            }
        }

        // 4. DRAWFORE (`fastmask` for Mask, else `fastlay`)
        for cmd in &self.fore {
            if let Some(sp) = resolve_bg_sprite(cmd.coded_img, bg1, bg2) {
                if cmd.op == HiresOp::Mask {
                    fastmask(page, sp, usize::from(cmd.xco), usize::from(cmd.yco));
                } else {
                    fastlay(page, sp, usize::from(cmd.xco), usize::from(cmd.yco), cmd.op);
                }
            }
        }
    }
}
