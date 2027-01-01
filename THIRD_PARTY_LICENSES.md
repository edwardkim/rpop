# 원작 및 외부 자료의 출처와 라이선스

이 문서는 rpop이 이식하거나 참고한 게임 자료의 출처, 원저작권 고지, 확인된 이용 조건을 기록합니다. [Cargo.toml](Cargo.toml)의 MIT 표기를 아래 자료에 일괄 적용하지 않습니다. 이 고지 자체로 원작의 이용·재배포 권한이 부여되지는 않습니다.

## Prince of Persia Apple II 원작

| 항목 | 내용 |
| --- | --- |
| 작품 | Prince of Persia, Apple II, 1989년 출시 |
| 원작자 및 원본 게임 소스의 저작권 고지 | `Copyright 1989 Jordan Mechner` · [TOPCTRL.S 원문](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/01%20POP%20Source/Source/TOPCTRL.S#L12) |
| 출처와 기준 버전 | [jmechner/Prince-of-Persia-Apple-II](https://github.com/jmechner/Prince-of-Persia-Apple-II/tree/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0) · `25243550b6e1d035d7b51b5d7e5114a83ebcb5c0` |
| 라이선스 안내 | 원본 [LICENSE](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/LICENSE)는 [README의 권리 안내](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/README.md#L15)를 참조하도록 명시합니다. |

원본 `LICENSE` 전문

> Please refer to the README file for licensing information.

원작자는 해당 소스를 연구하고 수정하거나 실행해 보는 데 이견이 없다고 밝힙니다. 동시에 이 설명으로 *Prince of Persia*에 관한 권리를 부여하지 않으며, 해당 게임의 제작·배포 권한은 Ubisoft에 있다고 명시합니다. 위 문서에서 원작 자료를 포함한 이식본의 재배포 허락은 확인되지 않았습니다.

### rpop에서 사용한 범위

- **저장소에 포함** — `01 POP Source/Source/`의 동작을 Rust와 웹 코드로 옮겼습니다. [애니메이션 명령](crates/pop-core/src/anim/seqtable.rs), [프레임 정의](crates/pop-core/src/anim/framedef.rs), [자동 시연 입력](crates/pop-core/src/demo.rs) 등 원작에서 옮긴 데이터도 소스에 포함됩니다. [파일별 검토 목록](docs/publication.md#소스에-포함된-자료)과 [원본 모듈 대응표](docs/architecture.md)를 함께 참조하세요.
- **고등학생용 수업** — [관계도와 해설](docs/tech/README.md)은 원작의 모듈과 메모리 배치를 다룹니다. [실험실](docs/tech/gate-lab.html)과 [Rust 실습](docs/tech/gate.rs)은 [`COLL.S`의 `gatebarr?`](https://github.com/jmechner/Prince-of-Persia-Apple-II/blob/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0/01%20POP%20Source/Source/COLL.S#L1371-L1381)의 명령 순서와 문 높이 판정을 설명하고 재현합니다.
- **GitHub Pages** — [배포 작업](.github/workflows/ci.yml)은 위 기준 버전에서 `01 POP Source/Images/`의 이미지 표 16개와 `01 POP Source/Levels/`의 레벨 15개를 가져와 WASM 게임과 함께 제공합니다. [준비 도구](crates/pop-assets/src/lib.rs)가 `04 Support/DRAZ/SS/`의 `PAC.HG`와 `PAC.SS4`를 합성한 공주 방 배경 `PAC.PROOM`도 포함합니다. 이 게임 자료는 rpop의 Git 저장소에서 제외합니다.

프로젝트 관리자는 이미지와 레벨을 포함한 공개 배포를 승인했습니다. 원작 권리자의 별도 허락 문서는 이 저장소에 제공되지 않았습니다.

## 원작 기술 문서와 제작 기록

저장소에 Jordan Mechner의 [Prince of Persia Technical Information](docs/tech/popsource.pdf) 스캔본을 원본 그대로 포함합니다. 표지 날짜는 1989년 10월 12일이며 전체 28쪽입니다. [원작자 자료실](https://www.jordanmechner.com/en/library/)에서 문서의 출처를, [쪽별 검토 기록](docs/fidelity-audit.md#기술-문서와의-대조)에서 이식에 참고한 내용을 확인할 수 있습니다.

표지에는 **© 1989 Jordan Mechner. All rights reserved.** 라고 명시되어 있습니다. PDF에는 rpop의 MIT 표기가 적용되지 않으며, 별도 재배포 허락은 확인되지 않았습니다. Pages 게임 빌드에서는 PDF를 제외합니다.

[수업 가이드](docs/learning.md)는 [원작자의 제작 이야기](https://www.jordanmechner.com/en/games-movies/prince-of-persia/)를 참고했습니다. 제작 영상은 저장소에 포함하지 않습니다.

## PrinceJS 그래픽과 오디오

| 항목 | 내용 |
| --- | --- |
| 출처와 기준 버전 | [ultrabolido/PrinceJS](https://github.com/ultrabolido/PrinceJS/tree/822d2789b3a58523db914c635e33ada6794dff84) · `822d2789b3a58523db914c635e33ada6794dff84` |
| 패키지 라이선스 | [package.json](https://github.com/ultrabolido/PrinceJS/blob/822d2789b3a58523db914c635e33ada6794dff84/package.json#L15-L16)에 작성자 `ultrabolido`, 라이선스 `ISC`가 기재되어 있습니다. |
| 에셋의 출처와 조건 | [PrinceJS README](https://github.com/ultrabolido/PrinceJS/blob/822d2789b3a58523db914c635e33ada6794dff84/README.md#L3)는 MS-DOS판 자료를 사용한다고 설명합니다. 패키지의 ISC 표기가 아래 그래픽과 오디오의 재배포까지 허용한다는 근거는 확인되지 않았습니다. |

### 포함 파일과 쓰임

위 버전의 PrinceJS에서 프로젝트 관리자가 로컬에 준비한 여섯 파일을 [`third_party/princejs/`](third_party/princejs/)에 원본 그대로 보관합니다. [Pages 빌드](Makefile)는 이 사본을 사용합니다. PrinceJS 저장소를 추가로 내려받거나 JavaScript 코드를 가져오지 않습니다.

| PrinceJS 원본 경로 | rpop의 저장 경로 | Pages 제공 경로 | 내용 |
| --- | --- | --- | --- |
| [`src/assets/gfx/`](https://github.com/ultrabolido/PrinceJS/tree/822d2789b3a58523db914c635e33ada6794dff84/src/assets/gfx) | [`gfx/title.png`](third_party/princejs/gfx/title.png), [`gfx/title.json`](third_party/princejs/gfx/title.json) | `./assets/title/` | 타이틀·프롤로그·엔딩 등의 이미지와 10개 영역의 좌표 |
| [`src/assets/audio/`](https://github.com/ultrabolido/PrinceJS/tree/822d2789b3a58523db914c635e33ada6794dff84/src/assets/audio) | [`audio/music.ogg`](third_party/princejs/audio/music.ogg), [`audio/music.json`](third_party/princejs/audio/music.json) | `./assets/audio/` | 음악 녹음과 22개 구간의 재생 정보 |
| [`src/assets/audio/`](https://github.com/ultrabolido/PrinceJS/tree/822d2789b3a58523db914c635e33ada6794dff84/src/assets/audio) | [`audio/sounds.ogg`](third_party/princejs/audio/sounds.ogg), [`audio/sounds.json`](third_party/princejs/audio/sounds.json) | `./assets/audio/` | 효과음 녹음과 33개 구간의 재생 정보 |

[Pages 빌드 스크립트](scripts/prepare_audio.mjs)는 위 두 OGG 녹음을 FFmpeg로 변환해 같은 구간 정보로 재생하는 `./assets/audio/music.mp3`와 `./assets/audio/sounds.mp3`를 만듭니다. 이 브라우저 호환용 사본은 Pages에만 포함하고 Git에는 저장하지 않습니다. 아래의 녹음 관련 권리 고지는 변환본에도 적용됩니다.

[웹 화면 코드](web/src/main.ts)는 Apple II 화면 자료가 없는 장면에서 보조 이미지를 사용합니다. [웹 오디오 코드](web/src/audio.ts)는 게임 이벤트에 맞춰 녹음의 해당 구간을 재생합니다. 표의 수는 JSON에 등록된 영역과 구간의 수입니다. 선택적 이벤트 4개(`curtain`, `buildup`, `magic`, `start-timer`)는 이 녹음에 대응하는 구간이 없어 재생하지 않습니다.

위 MS-DOS판 그래픽과 녹음에 대한 권리자의 별도 재배포 허락 문서는 제공되지 않았습니다. rpop의 MIT 표기를 이 파일에 적용하지 않습니다. 웹 코드의 내장 합성 데이터는 이 녹음과 별개이며 출처와 이용 조건을 추가로 확인해야 합니다.

## 배포 범위

[학생용 별빛 배달부](web/public/learn/index.html)는 독립 실습입니다. `make classroom`으로 만든 ZIP에는 실습과 활동지 파일만 들어갑니다. 원작 게임 파일, PrinceJS 자료, 이식본의 WASM과 원작 기술 문서 PDF는 포함되지 않습니다.

게임 이식본의 소스와 웹 빌드는 포함하는 자료가 다릅니다. 공개할 때는 [배포 전 점검 목록](docs/publication.md)에 따라 실제 포함 자료와 해당 권리자의 허용 범위를 확인하세요.
