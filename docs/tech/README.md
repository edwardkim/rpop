# Apple II에서 Rust로 옮기는 게임 규칙

**문이 딱 인물의 키만큼 열렸다면 지나갈 수 있을까?** 1989년 Apple II용 *페르시아의 왕자*를 만든 개발자는 이 질문의 답을 6502 프로세서의 비트 하나에 남겼습니다. 그 비트가 오늘날 브라우저에서 실행되는 Rust의 `true`와 어떻게 이어지는지 추적해 봅시다.

[관계도 크게 보기](port-map.svg) · [명령 실험실](gate-lab.html) · [Rust 실습지](rust-lab.md) · [실행할 코드](gate.rs) · [교사용 해설](teacher.md)

## 수업을 시작하기 전에

정수의 나눗셈과 조건문을 알면 시작할 수 있습니다. 어셈블리와 Rust는 처음이어도 좋습니다. 한 차시는 50분입니다.

| 차시 | 질문 | 수업이 끝나면 남길 것 |
| --- | --- | --- |
| 1. 두 컴퓨터에서 같은 장면 만들기 | 키를 누르면 어떤 코드가 움직일까? | 아래 관계도에 표시한 입력부터 화면까지의 경로와 칸 번호 계산 |
| 2. 명령 일곱 개 읽기 | 한 줄을 빼면 어떤 입력에서 오류가 날까? | [실습지 1](rust-lab.md#1-명령을-따라가며-기록하기)의 추적표와 오류를 보이는 입력 한 쌍 |
| 3. Rust로 규칙 검증하기 | 이식한 함수가 같은 답을 내는지 어떻게 알까? | [실습지 2부터](rust-lab.md#2-rust-프로그램-실행하기) 직접 수정한 코드와 테스트 결과 |

GitHub에서는 HTML 파일을 누르면 코드가 보입니다. 저장소를 내려받아 압축을 풀고 **`docs/tech/gate-lab.html`을 브라우저로 여세요.** 실험실은 인터넷, 게임 파일, 서버 없이 작동합니다. 3차시에는 Rust 컴파일러가 필요합니다.

## 1. 같은 규칙을 다른 기계로 옮기기

게임을 다른 기기에서도 동작하게 옮기는 작업을 **포팅**이라고 합니다. 우선 무엇을 그대로 관찰할 수 있어야 하는지 정합니다. 예를 들어 같은 자세로 같은 문에 다가가면 멈추는 지점이 같아야 합니다. 그다음 두 기계에서 이 결과를 만드는 방법을 찾습니다.

- **Apple II**에서 6502는 한 번에 8비트의 수를 다룹니다. 프로세서 안의 작은 저장 공간을 레지스터라고 합니다. 계산에 주로 쓰는 `A`와 위치를 찾는 데 자주 쓰는 `X`, `Y`가 있습니다. 개발자가 `LDA` 같은 명령을 어셈블리 파일에 쓰면 어셈블러가 이를 6502가 실행할 기계어로 바꿉니다.
- **rpop**은 게임 상태와 규칙을 [Rust 엔진](../../crates/pop-core/src/lib.rs)에 담습니다. 같은 규칙을 내 컴퓨터용으로 컴파일해 테스트하고, 웹용으로는 [연결 코드](../../crates/pop-wasm/src/lib.rs)와 함께 WebAssembly(Wasm)로 컴파일합니다. 브라우저는 Wasm을 실행하고 [웹 코드](../../web/src/main.ts)가 키보드와 화면을 연결합니다.

이 차이 때문에 어셈블리 명령 여러 개가 Rust 식 하나로 줄기도 하고, 원작의 화면 전환 한 번을 Rust와 웹 코드가 나눠 맡기도 합니다.

### 이 게임을 옮길 때 Rust가 주는 이점

원작에서 문 상태를 담은 한 바이트를 Rust에서도 `u8`이라고 적으면 값의 범위가 코드에 드러납니다. 방을 읽는 함수는 `&`로, 바꾸는 함수는 `&mut`로 데이터를 빌립니다. 읽기만 허용한 함수가 실수로 문을 움직이려 하면 컴파일 단계에서 발견할 수 있습니다. 하지만 “같을 때도 통과”라는 규칙을 `>`로 잘못 쓰는 실수는 컴파일됩니다. 이 차이를 잡으려면 **실행 결과를 비교하는 테스트**가 필요합니다.

### 관계도 읽기

![왼쪽은 Apple II, 오른쪽은 Rust와 웹. 두 경로 모두 입력을 읽고, 장치와 인물의 상태를 갱신하고, 그림을 그려 화면에 표시한다. 문 높이 검사는 상태 갱신에 속한다.](port-map.svg)

**세로 화살표**는 각 환경의 진행 순서입니다. **가로 점선**을 따라가면 같은 일을 맡은 코드를 찾을 수 있습니다. 각 열에서 문 높이를 검사하는 곳에 동그라미를 치고, 그 결과가 화면에 나타날 때까지 남은 단계를 말해 보세요.

| 단계 | 원작에서 찾아볼 곳 | 이식본에서 찾아볼 곳 |
| --- | --- | --- |
| 입력 | [`STROBE`가 입력 읽기](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/01%20POP%20Source/Source/SPECIALK.S#L1343) | [`set_input`이 키 상태를 비트로 받기](../../crates/pop-wasm/src/lib.rs#L230) |
| 상태 갱신 | [`NextFrame`에서 장치와 인물 갱신](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/01%20POP%20Source/Source/TOPCTRL.S#L503-L526) | [`tick_gameplay`에서 한 단계 진행](../../crates/pop-core/src/lib.rs#L1048) |
| 그리기 | [`DRAWALL`에서 준비한 그림 목록 처리](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/01%20POP%20Source/Source/GRAFIX.S#L484) | [`draw_all`에서 순서대로 그리기](../../crates/pop-core/src/render/lists.rs#L157) |
| 표시 | [`PAGEFLIP`으로 보이는 화면 교체](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/01%20POP%20Source/Source/SUBS.S#L397) | [`present`에서 색 계산](../../crates/pop-core/src/video/mod.rs#L98) 후 [웹 캔버스에 표시](../../web/src/main.ts#L363-L388) |

그림은 본편에서 같은 방을 갱신하는 경우입니다. [원작의 반복문](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/01%20POP%20Source/Source/TOPCTRL.S#L366-L397)과 [웹의 반복문](../../web/src/main.ts#L839-L867)을 비교해 보세요. 게임 상태를 한 번 갱신하는 단위를 **틱**이라고 부릅니다. 웹은 지난 시간을 모아 두므로 브라우저가 화면을 한 번 그릴 기회에 게임은 여러 틱 진행하거나 한 틱도 진행하지 않을 수 있습니다.

> **그림의 색은 어디서 생길까?** Apple II의 게임 화면(HGR)은 한 줄에 40바이트를 씁니다. 한 바이트에서 일곱 점을 읽으므로 가로로 280개의 점이 있습니다. 남은 한 비트는 점의 가로 위치를 반 칸 옮기는 데 쓰입니다. [이식본의 비디오 코드](../../crates/pop-core/src/video/mod.rs)는 이 차이를 표현하려고 가로 560칸을 사용하고 빨강·초록·파랑·불투명도(RGBA) 값을 브라우저에 보냅니다.

## 2. 메모리에서 문 한 칸 찾기

[원작 기술 문서](popsource.pdf) 2~7쪽에서 방의 좌표를, 8~13쪽에서 칸과 물체의 정보를 살펴보세요. [`EQ.S`의 설계도](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/01%20POP%20Source/Source/EQ.S#L258-L265)와 [Rust의 `Blueprint`](../../crates/pop-core/src/game/level.rs#L1-L37)에는 방 24개를 담을 자리가 있습니다. 방 하나는 가로 10칸, 세로 3칸입니다. 칸마다 **종류**와 **상태**를 서로 다른 배열에 저장합니다.

예를 들어 5번 방, 맨 윗줄에서 왼쪽 여섯 번째 칸을 찾아봅시다. 방 번호는 1부터, 열과 행은 0부터 셉니다.

```text
방 안의 칸 번호    = 행 × 10 + 열          = 0 × 10 + 5 = 5
배열의 위치        = (방 번호 − 1) × 30 + 5 = 125
종류를 읽는 곳     = blue_type[125]
상태를 읽는 곳     = blue_spec[125]
```

[원작의 `RDBLOCK`](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/01%20POP%20Source/Source/CTRLSUBS.S#L149-L173)은 방의 시작 주소를 알아낸 뒤 `Y`에 방 안의 칸 번호를 넣습니다. Rust의 [`Blueprint::tile`](../../crates/pop-core/src/game/level.rs#L105-L111)은 방 번호와 칸 번호가 범위 안에 있는지 검사한 뒤 배열에서 두 값을 꺼냅니다.

### 왜 저장된 값은 36인데 종류 번호는 4일까?

한 바이트는 0 또는 1인 비트 여덟 개로 이루어집니다. 게임은 칸의 종류를 아래 다섯 비트에 넣고 나머지 세 비트에는 별도 표시를 둡니다. 필요한 자리만 1로 남긴 수를 **마스크**라고 합니다. 비트별 AND(`&`)는 양쪽이 모두 1인 자리만 1을 남깁니다.

```text
종류 바이트 예시     0010 0100     36   (0x24)
종류 마스크       & 0001 1111     31   (0x1f)
                  ─────────
읽어 낸 종류        0000 0100      4   (문)
```

`0x`는 16진수 표시입니다. [원작의 `idmask`](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/01%20POP%20Source/Source/EQ.S#L484-L486)와 Rust의 `0x1f`는 같은 값입니다. [종류 번호 목록](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/01%20POP%20Source/Source/BGDATA.S#L6-L26)에서 `gate`를 찾으세요. 이제 이 칸이 문인 것을 알았으니 두 번째 배열에서 상태값을 읽어 봅시다.

레벨 1의 이 칸에는 상태값이 `2`로 저장되어 있습니다. [게임 시작 시 초기화하는 코드](../../crates/pop-core/src/render/room.rs#L809-L823)는 이 값을 닫힌 문을 뜻하는 `0`으로 바꿉니다. 다음 실험의 `127`과 `128`은 문이 움직이는 도중을 가정해 넣은 값입니다.

**직접 계산**　2번 방의 맨 아랫줄 오른쪽 끝 칸은 두 배열에서 각각 몇 번째 인덱스일까요? 종류 바이트가 `0x84`여도 문일까요?

## 3. 문 높이 조건을 Rust로 옮기기

[원작의 `gatebarr?`](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/01%20POP%20Source/Source/COLL.S#L1371-L1381)는 문 상태값과 현재 인물 그림의 높이를 비교합니다. [여유값 `gatemargin`](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/01%20POP%20Source/Source/COLL.S#L62)은 6입니다. 다음 표는 상태값이 127이고 높이가 38일 때, 각 명령을 **마친 직후**의 기록입니다. `C`와 `Z`는 계산 결과에 따라 바뀌는 한 비트짜리 표시인 **플래그**입니다.

| 6502 명령 | 하는 일 | A | C | Rust에서 해당하는 부분 |
| --- | --- | ---: | ---: | --- |
| `LDA (BlueSpec),Y` | 방의 상태 배열 시작 주소에 Y를 더한 곳에서 한 바이트 읽기 | 127 | 기존 값 | `spec` |
| `LSR` | 비트를 오른쪽으로 한 칸 밀고 밀려난 비트를 C에 저장 | 63 | 1 | `spec >> 1` |
| `LSR` | 한 칸 더 밀기 | 31 | 1 | `spec >> 2` |
| `CLC` | 다음 덧셈에 쓸 C를 지우기 | 31 | 0 | Rust의 `+`에는 이전 C가 들어가지 않음 |
| `ADC #gatemargin` | A에 6과 C를 더하기 | 37 | 0 | `+ GATE_MARGIN` |
| `CMP imheight` | A를 그대로 두고 높이와 비교하기 | 37 | 0 | `>= height` |
| `RTS` | 호출한 곳으로 돌아가기 | 37 | 0 | `false` 반환 |

여기서는 6502의 이진 덧셈 모드를 가정합니다. `#`이 붙은 피연산자는 값 자체를 뜻하고, `imheight`는 높이가 저장된 곳을 가리킵니다. `CMP` 직후에는 A가 높이 이상이면 C가 1이고, 두 수가 같으면 Z도 1입니다. [호출한 쪽의 `BCC`](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/01%20POP%20Source/Source/COLL.S#L1402-L1410)는 C가 0이면 충돌을 확인하러 갑니다. [6502 명령어 참고표](https://www.masswerk.at/6502/6502_instruction_set.html)에서 명령에 따라 C의 역할이 어떻게 달라지는지 찾아보세요.

[이식본의 `gate_is_open`](../../crates/pop-core/src/physics/mod.rs#L146-L148)은 같은 계산을 합니다. 여기서는 실습 파일처럼 함수의 공개 범위 표기를 생략했습니다.

```rust
const GATE_MARGIN: u8 = 6;

fn gate_is_open(spec: u8, height: u8) -> bool {
    (spec >> 2) + GATE_MARGIN >= height
}
```

부호 없는 정수를 오른쪽으로 두 칸 밀면 4로 나눈 몫이 됩니다. `127`과 `128`은 1 차이지만 몫은 31에서 32로 바뀝니다. 여기에 6을 더하면 **37은 38에 못 미치고, 38은 38과 같아 통과합니다.** 가장 큰 입력 255도 계산 결과가 `63 + 6 = 69`라서 한 바이트 안에 들어갑니다.

[실제 경비병의 충돌 코드](../../crates/pop-core/src/combat/collision.rs#L15-L45)에서 `!gate_is_open(...)`의 `!`는 참과 거짓을 뒤집습니다. 문이 충분히 열리지 않았을 때 충돌 후보가 되기 때문입니다. 최종 위치는 방향과 인물 그림이 문에 겹친 정도에도 달려 있습니다. 127과 128은 [경비병 후퇴 테스트](../../crates/pop-core/tests/guard_collision.rs#L89-L114)에 넣은 동작 중의 상태값입니다.

**다음 실험**　`CLC` 한 줄이 사라졌을 때 127과 128 중 어느 쪽의 결과가 바뀔까요? [실습지에 예상을 적고 실행해 보세요.](rust-lab.md)

---

[전체 모듈 대응표](../architecture.md) · [원작 기술 문서와의 대조](../fidelity-audit.md#기술-문서와의-대조) · [출처와 이용 조건](../../THIRD_PARTY_LICENSES.md) · [프로젝트 첫 화면](../../README.md)
