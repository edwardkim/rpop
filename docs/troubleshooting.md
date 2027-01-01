# 트러블슈팅

같은 증상이 다시 보이면 아래에서 가장 가까운 항목을 찾아 정상 동작과 비교합니다. 수정 차수별 원본 대조 근거는 [이식 검토 기록](fidelity-audit.md)에 있습니다.

| 증상 | 먼저 확인할 항목 |
| --- | --- |
| 공주와 재상이 두 번 보이거나 빈 방에도 남는다. 모래시계가 겹친다. | [TS-001 · 컷 6과 배경 파일](#ts-001-공주-방-컷신) |
| 공주가 오른쪽을 볼 때 밀린다. 얼굴이나 쥐가 가려진다. | [TS-001 · 컷 1과 컷 4의 좌표 및 그리기 순서](#좌표와-그리기-순서) |
| 문살이 엉뚱한 위치에서 인물을 가리거나 문 높이가 어긋난다. | [TS-002 · 문살](#ts-002-문살) |
| 마지막 체력이 깜박일 때 화면 아래에 잔상이 남는다. | [TS-003 · 체력 표시](#ts-003-체력-표시) |
| 로컬에서 작동하지만 GitHub Pages에서 WASM 또는 레벨을 찾지 못한다. | [TS-004 · GitHub Pages](#ts-004-github-pages) |
| 인트로를 건너뛰거나 아이폰에서 `Audio: OST ON`인데도 조용하다. | [TS-005 · 인트로와 소리](#ts-005-인트로와-소리) |

명령은 저장소 루트에서 실행합니다. 필터를 지정한 테스트에서 `running 0 tests`가 나오면 테스트 이름과 옵션을 확인하세요. [새 문제 기록 방법](#기록-방법)

## TS-001 공주 방 컷신

**해결 · 2027-01-01** · 합성 자료 검사 2건과 원본 자료 검사 1건 통과 · [브라우저 확인 결과와 원본 대조](fidelity-audit.md#13차-이후-플레이-테스트에서-발견한-공주-방-인물-겹침)

### 먼저 컷 6으로 구분하기

[로컬 실행 환경](../README.md#로컬-자료로-실행하기)에서 `Princess` → `Cutscene`을 선택합니다. 같은 장면은 `Replay Cut`으로 다시 봅니다.

| 확인 순서 | 정상 화면 | 다르면 확인할 곳 |
| --- | --- | --- |
| Cut 6 — Time Expired | 방에 모래시계가 보이고 공주와 재상은 없다. | 정지한 인물이 남으면 배경 파일부터 확인한다. |
| Cut 0 — Vizier's Ultimatum | 처음에는 모래시계가 없고 재상이 오른쪽에서 들어온다. | 처음부터 모래시계나 고정된 재상이 보이면 배경 선택을 확인한다. |
| Cut 1 — Waiting | 오른쪽을 보는 공주의 첫 이미지가 280픽셀 좌표계에서 x=103부터 시작한다. | 방향에 따라 위치가 달라지면 좌우 반전 기준점을 확인한다. |
| Cut 4 — Mouse Returns | 쥐가 화면 밖에서 출발해 들어온다. | 재생 중 몸이 겹칠 때 가려지는 순서를 확인한다. |

### 배경 선택과 갱신

이전에는 공주와 재상이 이미 그려진 `04 Support/DRAZ/IP/PAC.PROOM` 위에 인물을 다시 그렸습니다. 이 파일을 공주 방 배경으로 복사하면 같은 증상이 재현됩니다.

1. [배경 준비 함수 `load_princess_room`](../crates/pop-assets/src/lib.rs)는 `01 POP Source/Screens/PAC.PROOM`이 있으면 그대로 사용합니다. 이 파일에 인물이나 모래시계가 그려져 있는지 먼저 확인합니다.
2. 별도 파일이 없으면 `04 Support/DRAZ/SS/PAC.HG`의 모래시계 자리를 같은 폴더의 `PAC.SS4` 바닥으로 채웁니다. 둘 중 하나라도 없으면 공주 방 배경이 준비되지 않습니다. [입력 경로와 우선순위](publication.md#공주-방-배경)
3. 원본은 보존하고 `make dev`로 WASM과 에셋을 함께 갱신합니다. 서버가 이미 실행 중이면 `make wasm stage-assets` 후 브라우저에서 캐시를 무시하고 새로고침합니다. `make check-web`은 에셋을 갱신하지 않습니다.
4. 여전히 다르면 브라우저 개발자 도구의 네트워크 탭에서 `/assets/manifest.json`의 `screens`에 `PAC.PROOM`이 있고 `/assets/screens/PAC.PROOM` 요청이 성공했는지 확인합니다. [웹 로더](../web/src/main.ts)는 목록에 있는 화면만 읽으므로 디스크에 남은 파일만으로는 로드 여부를 알 수 없습니다.

### 좌표와 그리기 순서

- **좌우 반전** — 컷 1에서 공주의 왼쪽 끝이 x=103에서 x=128로 밀렸습니다. [`frame_screen_x`](../crates/pop-core/src/physics/mod.rs)는 280픽셀 좌표로 변환한 뒤 홀수 픽셀을 보정합니다. [`lay`](../crates/pop-core/src/video/hires.rs)가 반전 기준점인 오른쪽 끝(x=124)에서 너비를 빼므로 호출부에서 너비를 더하지 않습니다.
- **얼굴과 몸의 겹침** — 이전에는 항상 공주를 마지막에 그렸습니다. [컷신 렌더러](../crates/pop-core/src/cutscene.rs)는 얼굴 마스크를 두 인물보다 먼저 적용하고, 이미지 하단 좌표 `y + frame.dy`가 큰 인물부터 그립니다. 값이 같을 때는 공주를 나중에 그립니다.

### 회귀 검사와 한계

기존에는 압축을 풀고 밝은 픽셀 수와 애니메이션 진행을 확인했습니다. 배경에 인물이 이미 포함돼 있어도 이 검사를 통과했습니다.

원본 자료 없이 아래 명령으로 배경 선택·합성과 인물 겹침 순서를 각각 1건씩 검사합니다.

```sh
cargo test --locked -p pop-assets --lib tests::optional_screens_are_staged_once_in_manifest_order -- --exact
cargo test --locked -p pop-core --test cutscene overlapping_actors_use_frame_height_then_keep_the_princess_in_front_on_ties -- --exact
```

로컬에 [이미지, 레벨과 공주 방 자료](publication.md#git에서-제외하는-자료)가 있으면 아래 검사 1건도 실행합니다. 일반 CI에서는 건너뜁니다.

```sh
cargo test --locked -p pop-assets --test original_assets princess_room_openings_match_the_original_screen_anchors -- --ignored --exact
```

[원본 자료 검사](../crates/pop-assets/tests/original_assets.rs)는 컷 0~8의 **첫 화면**을 원본 좌표로 계산한 화면과 바이트 단위로 비교합니다. 별도 `Screens/PAC.PROOM`이 있으면 배경에 인물과 모래시계가 있는지 검사하는 부분은 생략합니다. 이때도 컷 6과 컷 0을 직접 확인하세요. 합성한 배경이 출시판 디스크와 동일한지는 확인하지 못했습니다.

## TS-002 문살

**해결 · 2027-01-01** · 문살 검사 3건 통과 · [13차 화면 대조](fidelity-audit.md#원본과-대조한-화면-처리)

`Rooms`에서 문이 있는 방을 보고 `Play`에서 주인공을 문과 같은 칸, 옆 칸에 차례로 둡니다. 이전에는 문살을 전경에 덧그리는 조건과 높이 계산이 원본과 달랐습니다. [방 렌더러](../crates/pop-core/src/render/room.rs)는 탐색 중에는 배경에만, 플레이 중에는 주인공이 문과 같은 칸에 있을 때만 전경에도 문살을 그립니다. 두 경우 모두 `gate_bounds`로 높이를 계산합니다.

원본 없이 합성 방에서 검사합니다. 결과에서 `explorer_draws_gate_bars`로 시작하는 검사 1건과 `gate_overlay`로 시작하는 검사 2건을 확인합니다.

```sh
cargo test --locked -p pop-core --lib render::room::tests::
```

## TS-003 체력 표시

**해결 · 2027-01-01** · 체력 표시 검사 1건 통과 · [13차 화면 대조](fidelity-audit.md#원본과-대조한-화면-처리)

주인공과 상대의 체력이 한 칸일 때 화면 양쪽의 표시가 켜지고 꺼지는 두 프레임을 비교합니다. 마지막 칸이 꺼질 때 기존 픽셀을 지우는 처리가 빠져 있었습니다. [체력 표시 함수](../crates/pop-core/src/render/hud.rs)는 양쪽에 `blank` 마스크를 AND 연산으로 적용하고 상대 쪽은 좌우로 뒤집습니다.

원본 없이 합성 배경에서 양쪽 마스크와 점멸을 1건 검사합니다.

```sh
cargo test --locked -p pop-core --lib render::hud::tests::one_hp_blinks_with_blank_masks_on_both_sides_of_the_screen -- --exact
```

## TS-004 GitHub Pages

**재현**　게임을 `/rpop/` 아래에서 제공할 때 문서 루트를 기준으로 `/assets/manifest.json`을 요청하면 저장소 이름이 빠져 404가 발생합니다. 소스 검사 전용 빌드는 게임 자료도 준비하지 않습니다.

**확인**　[배포 기록](https://github.com/edwardkim/rpop/actions/workflows/ci.yml)에서 빌드와 배포가 모두 성공했는지 확인합니다. 개발자 도구에서 `/rpop/assets/` 아래 WASM, `manifest.json`, `levels/LEVEL1`, `screens/PAC.PROOM`이 모두 200인지 확인하세요. WASM의 응답 형식은 `application/wasm`입니다.

**수정과 회귀 검사**　[Vite](../web/vite.config.ts)의 Pages 모드는 상대 경로를 사용하고, [웹 로더](../web/src/main.ts)는 목록에 있는 자료만 읽습니다. `make pages`가 [허용된 파일과 1레벨 구동](../scripts/check_pages.mjs)을 확인합니다. 하위 경로에서 브라우저로 새 게임, `Esc` 일시정지, `Space` 재개, 방향키와 교실 링크를 따로 확인하세요. 배포 권한 문제는 [Pages 설정](publication.md#github-pages-배포)에서 확인합니다.

## TS-005 인트로와 소리

**이전 동작**　초기 Pages 빌드는 1레벨로 곧장 진입했고, 배포 목록에서 타이틀과 녹음을 제외했습니다. 자동 재생이 제한되면 브라우저가 첫 입력까지 오디오를 보류할 수도 있습니다.

**정상 동작**　첫 화면은 궁전입니다. 자동 재생이 허용되면 소리가 켜진 상태로 바로 진행합니다. 시작 창이 뜨면 **소리 켜고 시작**이나 `Enter`로 첫 장면과 음악을 함께 시작합니다. 이 입력 한 번에 1레벨로 넘어가면 [웹 입력 등록 순서](../web/src/main.ts)를 확인합니다. 인트로 입력은 게임 입력을 등록하기 전에 처리합니다.

**확인 방법**

1. `make pages`로 [배포 파일 검사](../scripts/check_pages.mjs)를 실행합니다. `assets/manifest.json`에 `title` 2개와 `audio` 6개가 있어야 합니다. 타이틀 2개와 오디오 4개는 [PrinceJS 사본](../THIRD_PARTY_LICENSES.md#포함-파일과-쓰임)과 동일하며, MP3 2개는 [빌드 중 변환](../scripts/prepare_audio.mjs)합니다.
2. 네트워크 탭에서 두 오디오 JSON과 음악·효과음별로 선택한 OGG 또는 MP3의 응답을 확인합니다. [오디오 코드](../web/src/audio.ts)는 첫 장면을 진행하기 전에 녹음을 디코딩합니다. 형식을 지원하지 않거나 디코딩에 실패하면 해당 녹음만 다른 형식으로 시도합니다.
3. 자동 재생을 제한하고 다시 열어 첫 입력 후 음악이 한 번만 시작되는지 봅니다. 소리 없이 시작한 경우 상단의 `Audio`로 다시 켭니다. `npm --prefix web test`는 오디오 상태 전환을 모의 검사합니다. 기기 음량과 브라우저의 실제 재생 권한은 별도로 확인합니다.

### 아이폰에서 켜짐으로 표시되지만 무음인 경우

**수정 후 실기기 검증 대기 · 2027-01-01**　아이폰에서 인트로를 시작한 뒤 `Audio: OST ON` 또는 `Audio: ON`이 표시돼도 소리가 들리지 않는다는 제보가 있었습니다.

- 두 표시는 Web Audio가 실행 중이라는 뜻입니다. `OST ON`은 하나 이상의 녹음도 준비됐다는 뜻입니다. 스피커 출력은 별도로 확인해야 합니다.
- 기존 코드는 브라우저의 기본 오디오 세션을 사용했습니다. [WebKit의 무음 모드 동작](https://bugs.webkit.org/show_bug.cgi?id=252746#c2)과 [앱 전환 시 재생 중단](https://developer.mozilla.org/en-US/docs/Web/API/BaseAudioContext/state)이 가능한 원인입니다. [iOS 18.4부터 OGG를 지원](https://webkit.org/blog/16574/)하므로 형식만으로 원인을 단정할 수 없습니다.
- [오디오 코드](../web/src/audio.ts)는 지원되는 환경에서 [세션 유형](https://developer.mozilla.org/en-US/docs/Web/API/AudioSession/type)을 `playback`으로 설정하고 음소거하거나 화면을 떠나면 이전 값으로 돌립니다. [시작 버튼](../web/src/main.ts)을 터치하는 동안 오디오를 활성화하고, 화면 복귀 시 중단된 재생을 다시 시도합니다.
- `npm --prefix web test`로 세션 변경, 음소거 유지, 녹음별 형식 전환을 검사했습니다. Linux의 WebKit과 Chromium에서 로컬 배포본으로 인트로의 출력 신호와 1레벨 효과음 시작을 확인했습니다. 세션 변경과 앱 전환은 모의 검사했습니다.
- 실기기에서는 Safari 새 탭에서 **소리 켜고 시작**을 선택하고 인트로 음악과 1레벨 발소리를 각각 확인합니다. 다른 앱에 다녀온 뒤 다시 이동합니다. 조용하면 미디어 음량과 Bluetooth 출력 대상을 확인하고, 무음 모드를 바꾸면 달라지는지 기록합니다.

## 기록 방법

1. 증상과 관련 모듈로 기존 항목을 찾습니다. 같은 원인이 재발하면 기존 번호를 유지하고 재발 날짜, 달라진 조건과 추가 검사를 덧붙입니다. 원인이 다르면 다음 번호를 부여하고 맨 위 색인에 링크를 추가합니다.
2. 원인을 조사하는 동안에는 관찰한 사실과 가설을 구분합니다. 수정 후에는 재현 절차를 다시 실행하고 통과한 검사와 확인하지 못한 범위를 기록합니다. 화면 문제라면 정지 화면과 재생 중 동작을 구분합니다.
3. 수정과 함께 문서를 갱신합니다. 테스트 이름이나 실행 방법이 바뀌면 해당 명령도 다시 실행해 갱신합니다. 개인 경로, 인증정보, 원본 파일과 생성한 에셋은 기록에 넣지 않습니다.

```md
## TS-NNN 짧은 증상명

**조사 중 / 수정 후 검증 대기 / 해결 · YYYY-MM-DD** · 관련 코드 또는 검토 기록 링크

- 재현 환경과 순서, 기대한 동작과 실제 동작
- 원인을 구분하는 관찰 결과와 확인된 원인
- 수정한 위치와 유지해야 할 동작
- 회귀 검사 명령, 필요한 자료, 실행 결과와 미확인 범위
- 재발 시 날짜, 변경된 조건과 대응
```
