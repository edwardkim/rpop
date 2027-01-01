# 6502 Assembly → Rust Migration Architecture

원본 `01 POP Source/Source/*.S` 및 바이너리 에셋과 본 Rust 워크스페이스 간의 매핑입니다.

6502와 Rust가 처음이라면 [고등학생용 포팅 수업](tech/README.md)에서 [입력부터 화면 표시까지의 관계도](tech/port-map.svg)를 보고 문 높이 판정 한 가지를 먼저 따라가 보세요.

## 1. 비디오 하드웨어 (`pop-core::video`)

원본 Prince of Persia Apple II는 두 가지 Apple II 비디오 모드를 모두 사용합니다 (`MASTER.S` 참고):
- **DHGR (Double Hi-Res, 560×192 mono / 140×192 16-color)**: 타이틀, 프롤로그, 에필로그 (`MASTER.S`, `UNPACK.S`)
- **HGR (Single Hi-Res, 280×192, 6 artifact colors)**: 실제 게임플레이 (`HIRES.S`, `HRTABLES.S`, `GRAFIX.S`, `GAMEBG.S`)

`pop-core::video`는 두 모드를 공통 560×192 RGBA8888 프레임버퍼로 디코딩하며, 브라우저 Canvas 2D에서 4:3 CRT 비율로 출력합니다.

## 2. 원본 파일별 마이그레이션 매핑

| 원본 파일 (`01 POP Source/`) | 목표 모듈 | 역할 |
|---|---|---|
| `HRPARAMS.S`, `HRTABLES.S`, `HIRES.S` | `pop-core::video::hgr` | HGR 스캔라인 인터리브, 시프트/마스크/XOR 블리터, Peel 버퍼 |
| `UNPACK.S` | `pop-core::video::unpack` | DHGR/HGR 압축 이미지(SngExpand, DblExpand, DeltaExp) 디코더 |
| `MASTER.S`, `UNPACK.S`, `GRAFIX.S` | [title.rs](../crates/pop-core/src/title.rs) · [unpack.rs](../crates/pop-core/src/video/unpack.rs) · [웹 화면 선택](../web/src/main.ts) | DHGR 배경과 문자 합성, 두 번째 타이틀에서 시연으로 전환, 엔딩의 검은 화면과 키 입력 대기 |
| `GRAFIX.S`, `GAMEBG.S`, `BGDATA.S` | `pop-core::render` | 배경/전경/와이프/미드/피일 이미지 리스트 및 방 렌더링 |
| `FRAMEADV.S`, `GAMEBG.S` | [room.rs](../crates/pop-core/src/render/room.rs) · [hud.rs](../crates/pop-core/src/render/hud.rs) | 주인공의 위치에 따른 문살 전경, 체력 한 칸의 점멸과 배경 마스크 |
| `FRAMEADV.S`, `CTRLSUBS.S`, `MOVER.S` | [order.rs](../crates/pop-core/src/render/order.rs) · [lists.rs](../crates/pop-core/src/render/lists.rs) | 인물과 물체를 칸별로 정렬하고 낙석의 네 부분과 검, 피격 표시의 그리기 순서를 결정 |
| `EQ.S`, `GAMEEQ.S`, `TABLES.S` | `pop-core::game::*` | 상수, 블루프린트(`LEVEL0..14`), 캐릭터/오브젝트 상태 |
| `SEQTABLE.S`, `SEQDATA.S`, `FRAMEDEF.S`, `FRAMEADV.S` | [anim](../crates/pop-core/src/anim/mod.rs) · [원본 대조 검사](../crates/pop-assets/tests/checks/sequences.rs) | 애니메이션 명령과 프레임 테이블, 원본의 분기 주소를 상대 위치로 바꾼 뒤 전체 명령열과 대조 |
| `CTRL.S`, `CTRLSUBS.S`, `COLL.S` | `pop-core::physics` | 주인공/적 조작, 바닥/벽/낭떠러지/칼 충돌 판정 |
| `CTRLSUBS.S`, `TOPCTRL.S`, `FRAMEADV.S` | [crop.rs](../crates/pop-core/src/physics/crop.rs) · [room.rs](../crates/pop-core/src/render/room.rs) | 주인공·상대·검의 가림 범위, 계단 문 높이와 거울 왼쪽 경계 |
| `MOVER.S`, `MOVEDATA.S` | `pop-core::objects` | 문(Gate), 발판, 낙석, 가시, 초퍼, 횃불, 포션 상태 머신 |
| `AUTO.S` | `pop-core::combat` | 경비병 AI, 12종 스킬 테이블, 검 충돌/방어/찌르기 |
| `MASTER.S`, `TOPCTRL.S`, `MISC.S`, `SUBS.S`, `SPECIALK.S` | `pop-core::lib` / `pop-core::game` | 메인 루프, 배너와 일시정지, 레벨 전환, 공주 컷신 및 엔딩 |
| `SUBS.S`, `GRAFIX.S`, `GAMEBG.S` | [cutscene.rs](../crates/pop-core/src/cutscene.rs) · [game-tick.ts](../web/src/game-tick.ts) · [main.ts](../web/src/main.ts) | 컷신 0~8의 동작 순서와 프레임 간격, 실제 재생 여부에 따른 대기와 무음 진행, 섬광 표시 |
| `SPECIALK.S`, `GRAFIX.S`, `TOPCTRL.S` | [input.rs](../crates/pop-core/src/input.rs) · [keyboard-input.ts](../web/src/keyboard-input.ts) · [lib.rs](../crates/pop-core/src/lib.rs) | 새 키 입력과 현재 버튼 상태 구분, 일시정지와 한 프레임 진행, 시연 종료 판정 |
| `GRAFIX.S`, `SPECIALK.S`, `MISC.S`, `VERSION.S` | [gamepad.ts](../web/src/gamepad.ts) · [WASM 입력](../crates/pop-wasm/src/lib.rs) · [Joystick](../crates/pop-core/src/input.rs) · [버전 표시](../web/src/main.ts) | 게임패드 중심 보정, 축 반전과 장치 선택, 버전 표시 중 입력 대기 |
| `SPECIALK.S`, `SUBS.S`, `TOPCTRL.S`, `MISC.S` | [timer.rs](../crates/pop-core/src/timer.rs) · [death.rs](../crates/pop-core/src/death.rs) · [save.rs](../crates/pop-core/src/save.rs) | 분당 725프레임 시계, 시간 안내 순서, 사망 후 재시작과 타이틀 복귀, 브라우저 저장 형식 변환 |
| `SOUND.S`, `SOUNDNAMES.S` | [audio.rs](../crates/pop-core/src/audio.rs) · [audio.ts](../web/src/audio.ts) | 오디오 신호 전달, 로컬 녹음 재생과 Web Audio 효과음 처리 |
| `TOPCTRL.S`, `SPECIALK.S`, `AUTO.S`, `GRAFIX.S` | [music.rs](../crates/pop-core/src/music.rs) · [objects](../crates/pop-core/src/objects/mod.rs) · [game-tick.ts](../web/src/game-tick.ts) | 본편 음악의 예약 기한과 발동 조건, 재생 중 횃불·입력 처리와 레벨 전환 |
| `Images/IMG.*`, `Levels/LEVEL*`, `PAC.PROOM` | `pop-assets` | 바이너리 이미지 테이블, 2,304바이트 레벨 블루프린트, 압축 화면 스테이징 |

### 본편 입력과 소리

[게임패드 입력](../web/src/gamepad.ts)은 브라우저의 처음 두 축을 0~70으로 환산합니다. `center_joystick(x, y)`가 현재 위치를 저장하고, 이후 매 틱 `set_joystick_axes(x, y)`로 갱신합니다. 브라우저는 패드의 두 행동 버튼을 키보드의 행동 비트와 합쳐 `set_input()`에 전달합니다. Rust는 키보드의 새 키와 정지 상태를 먼저 확인한 뒤 `Joystick::controls`에서 본편의 방향만 교체합니다. 시연 종료나 정지 해제 판정에 스틱의 움직임이 새 키로 들어가지 않습니다.

본편의 [효과음 처리](../crates/pop-core/src/audio.rs)는 프레임마다 처음 32개를 유지합니다. `finish_frame_audio()`는 아직 재생하지 않은 구간만 역순으로 바꾼 후 음악 조건을 확인합니다. `Engine::take_audio_events()`는 완료된 구간만 반환합니다. 여러 프레임을 한 번에 읽어도 프레임 순서는 유지되며, 레벨 초기화 때 등록한 소리는 첫 게임 프레임까지 남습니다. `AudioQueue`를 직접 쓰면 `drain_bytes()`가 현재 구간까지 마감합니다.

[웹 오디오](../web/src/audio.ts)는 매 틱 받은 순서대로 1/12초 안에 시작 시각을 배정합니다. 다음 효과음이나 본편 음악이 시작되면 앞 효과음을 끊습니다. 음악과 컷신의 문소리는 효과음 개수 제한에서 제외됩니다.

### 본편의 그리기와 음악 대기

`DrawLists`는 칸별 정렬에 필요한 임시 목록을 내부에 보관합니다. Rust에서 직접 생성할 때는 `DrawLists::new()` 또는 `DrawLists::default()`를 사용합니다. 기존 코드에서 구조체 리터럴로 만들었다면 생성자를 사용하도록 변경해야 합니다. 화면의 그리기 순서는 `mid`에서 확인할 수 있습니다.

한 프레임이 끝나면 `music_wait_cue()`와 `take_audio_events()`를 함께 읽습니다. 일치하는 녹음이 실제로 재생되는 동안에만 `tick_music()`을 호출하고 재생이 끝나거나 녹음이 없으면 `tick()`으로 계속합니다. `tick_music()`은 표시 중인 HGR 페이지에 불꽃 하나를 직접 그립니다. 계단에서 음악이 시작된 경우 다음 `tick()`은 경과 시간이나 입력을 추가로 사용하지 않고 레벨 전환을 마칩니다.

### 컷신을 구동하는 호스트

Rust에서 컷신을 직접 시작할 때는 `CutsceneState::start(cut_id, auto_return, remaining_seconds)`를 호출합니다. 시작 함수의 오디오 큐 인자를 제거했습니다. 이후 `tick`이 동작에 맞춰 신호를 보냅니다. 다음 프레임까지의 간격은 `pace_div` 대신 `frame_ms()`로 읽습니다.

[웹 호스트](../web/src/game-tick.ts)는 현재 컷신의 `music_wait_cue()`와 일치하는 녹음이 시작되면 `set_cutscene_playing(true)`를 호출합니다. 재생이 끝나거나 중단되면 다음 틱 전에 `false`를 전달합니다. 재생 중에도 매 틱 입력과 배경을 갱신합니다. 재생을 알리지 않는 호스트에서는 무음 진행 횟수를 자동으로 적용합니다. 섬광을 표시한 뒤에는 `finish_cutscene_flash()`로 같은 프레임의 공주 방을 표시할 수 있습니다.

## 3. 단계별 마이그레이션 로드맵

아래 완료 표시는 각 단계의 기능 구현을 뜻합니다. 원본과 대조한 결과와 남은 차이는 [동작 비교 보고서](fidelity-audit.md)에 정리했습니다.

1. **Phase 0 (완료)**: 워크스페이스 초기화, HGR/DHGR 디코더, `LEVEL*` 블루프린트 파서, WASM + Vite 호스트 파이프라인 검증
2. **Phase 1 (완료)**: `IMG.BGTAB*` / `IMG.CHTAB*` 스프라이트 파서(`video::sprite`), `HRTABLES.S` 테이블(`video::tables`), `HIRES.S` 블리터(`LAY`/`MLAY`/`FASTLAY`/`FASTMASK`/`FASTBLACK`/`LAYRSAVE`/`PEEL`) 구현 및 웹 인터랙티브 스프라이트 뷰어 연동
3. **Phase 2 (완료)**: `BGDATA.S` + `FRAMEADV.S` (`SURE`) + `GRAFIX.S` (`DRAWALL`) + `CTRLSUBS.S` (`GETSCRNS`) 마이그레이션 → 전체 15레벨 × 24방(Dungeon/Palace, 횃불/포션/게이트/출구/가시/초퍼) Apple II HGR 렌더링 및 웹 Room Explorer 연동
4. **Phase 3 (완료)**: `FRAMEDEF.S` (240+40+85 프레임, 50 검 프레임) + `SEQTABLE.S` (114 시퀀스 / 2,546바이트 바이트코드) + `CTRL.S` / `CTRLSUBS.S` / `COLL.S` / `SUBS.S` / `AUTO.S` 마이그레이션 → 주인공(Kid) 달리기·걷기·점프·매달리기·기어오르기·낙하·벽 충돌·방 전환 플레이 가능 구현
5. **Phase 4 (완료)**: `MOVER.S` / `MOVEDATA.S` (발판·게이트·출구·흔들리는 바닥/낙석·가시·초퍼) + `AUTO.S` / `CTRL.S` (`FightCtrl`, 경비병 AI 12종 스킬 테이블, 검 충돌/방어/찌르기, 포션/검 줍기) + `GAMEBG.S` (체력 미터 HUD, 검 오버레이) 구현
6. **Phase 5 (완료)**: `UNPACK.S` (`SNGEXPAND`/`DBLEXPAND`/`DELTAEXP`) + `PAC.PROOM` 공주 방 컷신(횃불/별/모래시계/침대 기둥 오버레이) + 60분 타이머·일시정지·`LEVEL X` / `XX MINUTES LEFT` / `PRESS BUTTON TO CONTINUE` HUD 배너 + Level 14 Room 5 승리 엔딩 + 1-bit 멀티노트 팡파르/승리/사망 사운드 완성
