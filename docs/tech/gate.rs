//! 6502에서 Rust로 옮긴 문 높이 조건을 확인하는 독립 실습입니다.
//! 원작 레벨 파일이나 외부 크레이트 없이 실행됩니다.

const GATE: u8 = 4;
const GATE_MARGIN: u8 = 6;

// 실제 rpop의 physics::gate_is_open과 같은 식입니다.
fn gate_is_open(spec: u8, height: u8) -> bool {
    (spec >> 2) + GATE_MARGIN >= height
}

// 실습에서는 한 칸에 필요한 두 바이트를 묶어 표현합니다.
// 실제 Blueprint는 두 값을 서로 다른 배열에 둡니다.
struct Tile {
    raw_type: u8,
    spec: u8,
}

// None은 검사할 문이 없다는 뜻입니다. Some(false)는 문이 낮다는 뜻입니다.
fn check_tile(room: &[Tile], index: usize, height: u8) -> Option<bool> {
    let tile = room.get(index)?;
    let id = tile.raw_type & 0x1f;
    if id != GATE {
        return None;
    }
    Some(gate_is_open(tile.spec, height))
}

fn main() {
    let mut room = [Tile {
        raw_type: 0x24,
        spec: 127,
    }];
    let height = 38;

    for spec in [127, 128] {
        room[0].spec = spec;
        let result = match check_tile(&room, 0, height) {
            Some(true) => "통과",
            Some(false) => "막힘",
            None => "검사할 문 없음",
        };
        let limit = (spec >> 2) + GATE_MARGIN;
        println!("상태 {spec} ({spec:08b}) · 판정값 {limit} · 높이 {height} · {result}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equality_counts_as_clear() {
        assert!(!gate_is_open(127, 38));
        assert!(gate_is_open(128, 38));
        assert!(!gate_is_open(128, 39));
    }

    #[test]
    fn missing_gate_and_low_gate_are_different() {
        let room = [
            Tile {
                raw_type: 0x24,
                spec: 127,
            },
            Tile {
                raw_type: 1,
                spec: 128,
            },
        ];
        assert_eq!(check_tile(&room, 0, 38), Some(false));
        assert_eq!(check_tile(&room, 1, 38), None);
        assert_eq!(check_tile(&room, 2, 38), None);
    }

    // 6502에서 두 번째 LSR이 밀어낸 비트가 ADC에 들어가는 경우를 재현합니다.
    // 이 입력 범위에서 덧셈은 최대 70입니다. 다른 CPU 동작은 모델링하지 않습니다.
    fn by_steps(spec: u8, height: u8, clear_carry: bool) -> bool {
        let mut a = spec;
        a >>= 1;
        let mut carry = a & 1;
        a >>= 1;
        if clear_carry {
            carry = 0;
        }
        a += 6 + carry;
        a >= height
    }

    #[test]
    fn forgetting_clc_changes_the_answer() {
        assert!(!by_steps(127, 38, true));
        assert!(by_steps(127, 38, false));
    }

    #[test]
    fn compare_all_byte_pairs() {
        for spec in 0..=u8::MAX {
            for height in 0..=u8::MAX {
                let expected = by_steps(spec, height, true);
                assert_eq!(
                    gate_is_open(spec, height),
                    expected,
                    "spec={spec}, height={height}"
                );
            }
        }
    }
}
