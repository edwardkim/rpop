# 실습지 · 문이 열리는 최솟값 찾기

[수업 첫 화면](README.md) · [관계도](port-map.svg) · [명령 실험실](gate-lab.html) · [Rust 예제](gate.rs)

공책에 **예상 → 관찰 → 설명** 세 칸을 만드세요. 예상이 틀려도 지우지 마세요. 어떤 명령에서 생각과 결과가 갈렸는지가 오늘의 중요한 발견입니다.

## 1. 명령을 따라가며 기록하기

저장소에서 내려받은 `gate-lab.html`을 브라우저로 엽니다. 이 페이지는 일곱 명령의 계산과 Rust 식을 자바스크립트로 보여 줍니다. 실제 Rust 코드는 2단계에서 컴파일합니다.

1. **127 / 38**을 선택하고 **처음**을 누르세요. 첫 수가 문 상태값 `spec`, 둘째 수가 인물 그림의 높이 `height`입니다.
2. **다음 명령**을 한 번씩 누르며 표를 채우세요. A는 계산 중인 값, C는 캐리 플래그, Z는 결과가 0인지 나타내는 플래그입니다. `CMP`에서는 두 수의 차가 0이면 Z가 1입니다.
3. **128 / 38**을 누르고 다시 **처음**부터 진행하세요. 이전 명령으로 돌아가려면 해당 행을 눌러도 됩니다. 마지막 두 열에는 **`CMP` 직후**의 결과를 적으세요.

| 상태 / 높이 | 두 번째 `LSR` 후 A | 그때 C | `ADC` 후 A | `CMP` 후 C, Z | 통과 여부 |
| --- | --- | --- | --- | --- | --- |
| 127 / 38 | 31 | 1 | 37 | 0, 0 | 막힘 |
| 128 / 38 |  |  |  |  |  |
| 131 / 38 |  |  |  |  |  |
| 131 / 39 |  |  |  |  |  |
| 255 / 70 |  |  |  |  |  |

**숫자를 바꿔 보기**　`131 / 39`에서 문 상태만 1씩 올려 보세요. 처음 통과하는 값과 그 직전 값을 기록하세요. 높이가 70일 때는 상태값을 최대로 올려도 통과할 수 있을까요?

### 오류를 만드는 실험

`127 / 38`을 선택하고 **끝까지**를 누르세요. **오류 실험 · CLC 생략하기**를 켭니다. 지금 보이는 줄까지 자동으로 다시 계산됩니다.

- `CLC`를 생략하면 `ADC`가 실제로 더한 수는 6인가요, 7인가요? 바로 전 `LSR`에서 밀려난 비트로 설명하세요.
- 같은 조건으로 `128 / 38`과 `131 / 38`을 시험하세요. 덧셈 결과가 달라져도 통과 여부가 같은 경우를 찾으세요.
- 두 판정이 달라지는 입력을 하나 더 찾으세요. **생략하기를 끄고** 같은 입력이 정상으로 돌아오는지 확인하세요.

## 2. Rust 프로그램 실행하기

[`gate.rs`](gate.rs)를 새 실습 폴더에 복사하세요. 텍스트 편집기에서 복사본을 열고 그 폴더에서 터미널을 엽니다. `rustc --version`으로 [Rust 설치](https://doc.rust-lang.org/stable/book/ch01-01-installation.html)를 확인하세요. Rust 2024 에디션을 지원하는 컴파일러를 사용합니다. 이 한 파일은 별도 라이브러리나 게임 자료를 내려받지 않습니다.

**macOS와 Linux**

```sh
rustc --edition=2024 gate.rs -o gate
./gate
rustc --edition=2024 --test gate.rs -o gate_tests
./gate_tests
```

**Windows PowerShell**

```powershell
rustc --edition=2024 gate.rs -o gate.exe
.\gate.exe
rustc --edition=2024 --test gate.rs -o gate_tests.exe
.\gate_tests.exe
```

첫 두 줄은 소스를 실행 파일로 바꾸고 `main` 함수를 실행합니다. 다음 두 줄은 `#[test]`가 붙은 함수를 실행해 예상과 실제가 같은지 확인합니다. 코드를 고쳤다면 **저장하고 다시 컴파일**해야 결과가 바뀝니다.

```text
상태 127 (01111111) · 판정값 37 · 높이 38 · 막힘
상태 128 (10000000) · 판정값 38 · 높이 38 · 통과
```

처음에는 테스트 네 개가 통과합니다. 출력에서 `4 passed`를 찾으세요. 테스트의 실행 순서는 달라질 수 있습니다.

## 3. 데이터를 따라 Rust 읽기

### 숫자를 받아 답을 돌려주는 함수

```rust
fn gate_is_open(spec: u8, height: u8) -> bool {
    (spec >> 2) + GATE_MARGIN >= height
}
```

- `fn`은 함수의 시작입니다. 인수 두 개는 모두 [`u8`](https://doc.rust-lang.org/std/primitive.u8.html)입니다. 부호 없는 8비트 정수로 0부터 255까지 담습니다.
- `-> bool`은 결과가 `true` 또는 `false`라는 뜻입니다. `GATE_MARGIN`은 값이 6인 상수입니다. 함수의 마지막 식에 `;`를 붙이지 않으면 그 값이 반환됩니다.
- **실험**　`main` 안에서 `let height = 38;`을 `let height = 39;`로, 반복할 두 수를 `[131, 132]`로 바꾸세요. 컴파일하고 출력이 1단계의 예상과 같은지 확인하세요. 테스트의 입력도 함께 바뀌었을까요?

### 방을 빌려서 한 칸 읽기

```rust
fn check_tile(room: &[Tile], index: usize, height: u8) -> Option<bool> {
    let tile = room.get(index)?;
    let id = tile.raw_type & 0x1f;
    if id != GATE {
        return None;
    }
    Some(gate_is_open(tile.spec, height))
}
```

1. `struct Tile`은 종류와 상태를 한 묶음으로 정의합니다. `main`은 이 묶음이 들어 있는 배열 `room`을 소유합니다. `let`으로 이름을 붙이고 `mut`를 더하면 값을 바꿀 수 있습니다.
2. `&room`을 넘기면 함수가 배열을 잠깐 **빌려서** 읽습니다. `&[Tile]`은 연속된 칸들을 가리키는 읽기 전용 슬라이스 참조입니다. 함수가 끝나면 `main`이 같은 배열을 다음 반복에서도 사용할 수 있습니다. [Rust의 참조와 빌림](https://doc.rust-lang.org/book/ch04-02-references-and-borrowing.html)
3. `usize`는 배열 위치에 쓰는 정수입니다. `room.get(index)`는 칸이 있으면 `Some(칸의 참조)`를, 범위를 벗어나면 `None`을 줍니다. 뒤의 `?`는 `Some` 속의 값을 꺼냅니다. `None`이면 즉시 함수에서 `None`을 돌려줍니다.
4. `tile.raw_type & 0x1f`에서 두 수 사이의 `&`는 **비트별 AND**입니다. `&room`에서 값을 빌리는 기호와 위치를 비교하세요. 칸의 종류가 문이면 높이를 확인합니다.

`main`의 `match`는 `Option<bool>`의 세 가지 경우를 구별합니다. 아래에서 **한 번에 한 곳만** 고치고 실행한 뒤 되돌리세요.

| 실험할 코드 | 예상되는 반환값 | 출력 |
| --- | --- | --- |
| `raw_type: 0x24`, 상태 127, 높이 38 | `Some(false)` | 막힘 |
| 같은 문, 상태 128, 높이 38 | `Some(true)` | 통과 |
| 종류를 `raw_type: 1`로 바꾸기 | `None` | 검사할 문 없음 |
| `check_tile(&room, 0, height)`의 **두 번째 인수만** 1로 바꾸기 | `None` | 검사할 문 없음 |

마지막 실험에서 `room[0].spec`의 0은 그대로 두세요. 길이가 1인 배열에 `room[1]`로 직접 접근하면 범위를 벗어납니다. `get`을 쓴 이유가 여기에 있습니다.

## 4. 테스트가 오류를 찾는지 시험하기

테스트란 입력과 기대하는 결과를 미리 적어 두고 컴퓨터가 대조하게 하는 코드입니다. [Rust의 테스트 작성법](https://doc.rust-lang.org/book/ch11-01-writing-tests.html)

1. `gate_is_open`의 `>=`를 `>`로 바꾸세요. 결과가 달라질 입력을 먼저 하나 적으세요.
2. `--test`가 들어간 컴파일 명령과 그 아래 실행 명령을 다시 실행하세요. `equality_counts_as_clear`가 실패한 줄을 찾아 두 수가 각각 얼마인지 계산하세요.
3. `>=`로 복구하고 네 테스트가 모두 통과하는지 확인하세요.
4. 이번에는 `gate_is_open`의 중괄호 안을 지우고 직접 이식해 보세요. 첫 줄은 `let mut a = spec;`입니다. `LSR` 한 번은 `a >>= 1;`로, 여유값을 더하는 명령은 `a += GATE_MARGIN;`으로 옮길 수 있습니다. 마지막 줄에는 A와 높이를 비교하는 식을 넣으세요. `CLC`에 해당하는 줄이 필요한지도 생각해 보세요. 테스트 네 개로 확인합니다.
5. 아래 테스트를 파일 맨 끝, 마지막 `}` **다음 줄**에 추가하세요. `assert!`는 괄호 안이 참이어야 통과합니다. `!`는 참과 거짓을 뒤집습니다.

```rust
#[test]
fn tallest_clearance() {
    assert!(gate_is_open(255, 69));
    assert!(!gate_is_open(255, 70));
}
```

테스트를 다시 컴파일해 `5 passed`를 찾으세요. 높이 39에서 찾은 경계값으로 나만의 테스트도 한 개 작성해 보세요.

## 5. 더 해 보기 · 직접 문 올리기

이번에는 우리 게임의 규칙을 하나 만듭니다. **문만** 상태값을 `delta`만큼 올리되 255에서 멈추게 합니다. 실제 게임의 문 애니메이션과 별개인 연습입니다.

복사본의 `fn main()` 위에 다음 함수를 넣으세요. `&mut Tile`을 받으면 빌린 원본 칸을 바꿀 수 있습니다. `check_tile`에서 종류를 확인한 방법을 떠올려 `todo!()`를 교체하세요. [`saturating_add`](https://doc.rust-lang.org/std/primitive.u8.html#method.saturating_add)는 합이 자료형의 최댓값을 넘으면 최댓값을 돌려줍니다.

```rust
fn raise(tile: &mut Tile, delta: u8) {
    todo!()
}
```

아래 코드를 파일 맨 끝에 추가하고 테스트하세요. `assert_eq!`는 두 값이 같은지 확인합니다.

```rust
#[test]
fn raise_only_gates() {
    let mut gate = Tile { raw_type: 0x24, spec: 127 };
    let mut floor = Tile { raw_type: 1, spec: 127 };
    raise(&mut gate, 1);
    assert_eq!(gate.spec, 128);
    raise(&mut gate, 200);
    assert_eq!(gate.spec, 255);
    raise(&mut floor, 1);
    assert_eq!(floor.spec, 127);
}
```

### 막혔을 때

| 증상 | 확인할 것 |
| --- | --- |
| `rustc` 명령을 찾지 못함 | 설치 후 터미널을 새로 엽니다. 설치할 수 없다면 1단계 실험에서 여러 입력을 비교하세요. |
| `gate.rs` 파일을 읽지 못함 | 터미널의 현재 폴더에 `gate.rs`가 있는지, 파일명이 `gate.rs.txt`로 저장되었는지 확인합니다. |
| `expected bool, found ()` | `gate_is_open` 마지막 식의 끝에 붙인 `;`를 지웁니다. |
| `cannot assign` | 바꿀 값의 선언에 `mut`가 있는지, 함수가 `&mut Tile`을 받는지 확인합니다. |
| `not yet implemented` | `todo!()`가 남아 있습니다. 5단계의 규칙을 코드로 완성하세요. |

**제출하기**　추적표, `CLC`를 생략했을 때 판정이 달라지는 입력과 이유, 직접 쓴 경계값 테스트를 제출합니다. 마지막으로 “이 테스트가 모두 통과해도 실제 게임에서 추가로 확인할 것은 무엇인가?”에 한 문장으로 답하세요.

[수업 첫 화면으로 돌아가기](README.md) · [풀이와 확장 과제](teacher.md)
