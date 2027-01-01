# rpop

**[브라우저에서 바로 플레이](https://edwardkim.github.io/rpop/)** · [어린이 게임 교실 열기](https://edwardkim.github.io/rpop/learn/index.html) · [빌드 및 배포 기록](https://github.com/edwardkim/rpop/actions/workflows/ci.yml)

GitHub Pages에서는 **소리가 기본으로 켜진 상태**로 인트로부터 시작합니다. 브라우저가 자동 재생을 제한하면 **소리 켜고 시작**을 누르거나 `Enter`를 누르세요. 인트로가 진행될 때 `Enter`를 누르거나 화면을 클릭하면 1레벨로 넘어갑니다. 상단의 **Audio**로 소리를 끄거나 다시 켤 수 있습니다.

키보드의 `←` `→`로 이동하고 `↑`로 점프합니다. `Shift`로 매달리거나 물건을 줍고 `Esc`로 일시정지합니다. [전체 조작법](#모드와-조작법)

**페르시아의 왕자**가 어떻게 만들어졌는지 탐구하는 교육용 프로젝트입니다. 1989년 Apple II 원작의 동작을 Rust와 WebAssembly로 옮긴 비공식 이식본을 바탕으로, [초등학생은 자기 게임을 만들고](#어린이-게임-교실) [고등학생은 어셈블리의 규칙을 Rust로 옮겨 검증합니다](docs/tech/README.md).

## 어린이 게임 교실

**[수업 가이드와 예시 답안](docs/learning.md)** · [학생용 실습](web/public/learn/index.html) · [A4 활동지 두 장](web/public/learn/worksheet.html)

저장소를 내려받아 `web/public/learn/index.html`을 브라우저로 열어 보세요. GitHub에서 HTML을 클릭하면 소스가 표시됩니다. rpop을 실행 중이라면 상단의 **어린이 게임 교실**을 누르세요.

네 가지 실습은 창작 로봇 게임 **별빛 배달부**로 진행합니다. 원작 자료나 개발 도구 없이 모두 해 볼 수 있습니다. 왕자의 달리기나 실제 방 연결도 살펴보려면 교사용 컴퓨터에 [원작 자료와 이식본](#로컬-자료로-실행하기)을 별도로 준비하세요.

| 활동 | 직접 해 볼 일 |
| --- | --- |
| 1. 그림 움직이기 | 네 장의 그림을 반복해 로봇을 걷게 하고 같은 그림으로 방향을 바꿉니다. |
| 2. 길 코딩하기 | 화살표를 순서대로 넣고 로봇이 벽에서 멈추거나 발판으로 문을 여는 과정을 확인합니다. |
| 3. 버그 찾기 | 공주 방에서 발견한 문제를 로봇으로 재현하고 배경과 인물을 따로 검사합니다. |
| 4. 내 게임 만들기 | 방과 문 규칙을 바꾸고 세 줄짜리 설계도를 친구와 교환해 서로의 게임을 시험합니다. |

교실에 나눠 줄 때는 GNU Make와 Python 3가 있는 환경에서 `make classroom`을 실행하세요. `target/rpop-classroom.zip`에 실습과 활동지 파일만 담깁니다. 압축을 풀고 `index.html`을 열면 오프라인에서도 사용할 수 있습니다.

## 고등학생을 위한 Apple II와 Rust

**[3차시 수업 시작하기](docs/tech/README.md)** · [어셈블리와 Rust 관계도](docs/tech/port-map.svg) · [명령 실험실](docs/tech/gate-lab.html) · [Rust 실습지](docs/tech/rust-lab.md) · [교사용 해설](docs/tech/teacher.md)

문 상태값이 127일 때 막히던 인물이 128에서 통과하는 이유를 찾아봅니다. 저장소를 내려받고 `docs/tech/gate-lab.html`을 브라우저로 열면 6502 명령을 한 줄씩 따라가며 Rust 식과 비교할 수 있습니다. 마지막 차시에는 [gate.rs](docs/tech/gate.rs)를 직접 고치고 테스트합니다. 실험실은 오프라인에서 작동하며 코드 실습에는 Rust 컴파일러가 필요합니다.

## 원작 이식본과 개발 문서

[Prince of Persia Technical Information](docs/tech/popsource.pdf) · Jordan Mechner, 1989년 10월 12일, PDF 28쪽. [쪽별 대조 기록](docs/fidelity-audit.md#기술-문서와의-대조)에서 방의 구조, 인물의 좌표, 화면을 그리는 순서를 찾아볼 수 있습니다.

[트러블슈팅](docs/troubleshooting.md) · [아키텍처와 원본 모듈 대응표](docs/architecture.md) · [원본 비교와 수정 현황](docs/fidelity-audit.md) · [원작 및 외부 자료 라이선스](THIRD_PARTY_LICENSES.md) · [공개 전 확인 사항](docs/publication.md)

> Apple II 원본 저장소와 레벨·이미지 파일은 Git에서 제외합니다. [PrinceJS 보조 자료 6개](THIRD_PARTY_LICENSES.md#포함-파일과-쓰임)와 원작에서 옮긴 일부 데이터는 저장소에 포함합니다. 재배포 전 [자료별 이용 조건](docs/publication.md)을 확인하세요.

## 원본 자료 없이 확인하기

저장소 루트에서 실행합니다. Rust와 Cargo, GNU Make가 필요합니다. 첫 명령은 rustfmt와 Clippy가 없을 때만 실행하세요.

```sh
rustup component add rustfmt clippy
make check-rust
cargo test --workspace --locked
```

`make check-rust`는 워크스페이스 전체의 형식을 확인하고 테스트를 포함한 모든 대상에 Clippy를 실행합니다. 경고가 있으면 검사가 실패합니다. `cargo test`는 단위 테스트와 합성 레벨 테스트를 실행하고 로컬 원본 자료가 필요한 통합 테스트는 `ignored`로 표시합니다.

[GitHub Actions](.github/workflows/ci.yml)는 이 검사 후에 [공개용 게임을 빌드하고 테스트합니다](#github-pages-배포).

### 웹 빌드 확인

로컬에서 확인한 도구는 Rust 1.93.1, wasm-pack 0.14.0, Node.js 24, npm 11, GNU Make입니다. 첫 두 명령은 필요한 도구가 없을 때만 실행하세요.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-pack --locked --version 0.14.0
make web-install
make check-web
npm --prefix web test
```

`make web-install`은 `npm ci`로 잠금 파일에 맞춰 의존성을 다시 설치합니다. `make check-web`은 WASM 바인딩을 생성하고 웹 빌드를 메모리에서 검증합니다. 이때 로컬 에셋을 복사하지 않으며 기존 `web/dist/`도 변경하지 않습니다. 마지막 명령은 Node.js에서 짧은 입력과 동시 입력을 검사하고, 생성한 WASM과 합성 레벨로 일시정지, 시연 종료, 컷신 전환과 저장 상태 복원을 확인합니다.

## GitHub Pages 배포

[CI 워크플로](.github/workflows/ci.yml)는 푸시와 풀 리퀘스트마다 Rust 검사, 릴리스 WASM 빌드, TypeScript 검사와 웹 테스트를 실행합니다. 기본 브랜치에 푸시하면 검사에 성공한 `web/dist-pages/`를 [GitHub Pages](https://edwardkim.github.io/rpop/)로 배포합니다. 수동으로 다시 배포하려면 **Actions → CI and GitHub Pages → Run workflow**에서 기본 브랜치를 선택하세요.

`make pages`는 아래의 Apple II 자료와 웹 빌드 도구, `libmp3lame`을 지원하는 FFmpeg를 사용합니다. CI가 FFmpeg를 준비합니다. 로컬에서 실행 파일이 검색 경로에 없으면 `FFMPEG=/path/to/ffmpeg make pages`로 지정하세요.

Pages에는 게임용 이미지, 레벨, 인물 없는 공주 방 배경, 어린이 교실과 [PrinceJS 타이틀 그래픽·녹음](THIRD_PARTY_LICENSES.md#princejs-그래픽과-오디오)이 포함됩니다. 빌드할 때 OGG 녹음에서 브라우저 호환용 MP3를 만들고 WASM으로 인트로의 첫 오디오 이벤트와 1레벨 실행을 검사합니다. `web/dist/`와 `web/public/assets/`의 로컬 파일은 복사하지 않습니다. [배포 설정과 자료 범위](docs/publication.md#github-pages-배포)

## 로컬 자료로 실행하기

사용 권한이 있는 Apple II 자료가 `reference/Prince-of-Persia-Apple-II/` 아래에 있는 경우에만 다음 단계를 진행합니다. 필요한 경로는 [출처 문서](docs/publication.md)에 정리했습니다. 위의 웹 개발 도구와 의존성을 준비한 뒤 실행하세요.

```sh
make test
make inspect-assets
make dev
```

- `make test`는 Rust 단위 테스트와 합성 레벨 테스트를 실행하고 로컬 원본 디렉터리가 있으면 원본 자료를 쓰는 통합 테스트도 실행합니다. `make test-assets`는 원본 자료를 쓰는 테스트만 실행하며 원본이 없으면 실패합니다.
- [레벨 전환 검사](crates/pop-assets/tests/checks/campaign.rs)는 한 게임에서 1레벨부터 에필로그까지 진행합니다. 1~13레벨은 발판과 출구 근처로 이동해 경로 일부를 단축하고, 14레벨은 시작 위치에서 방향 입력으로 진행합니다. `01 POP Source/Source/`가 있으면 [애니메이션 명령 대조](crates/pop-assets/tests/checks/sequences.rs)도 실행합니다.
- `make dev`는 WASM 생성과 로컬 에셋 준비를 포함합니다. 터미널에 표시된 Vite 주소를 엽니다. 기본 주소는 <http://localhost:5173>입니다.
- 공주 방에 인물이 겹쳐 보이면 [컷 6으로 배경 문제를 구분하는 방법](docs/troubleshooting.md#ts-001-공주-방-컷신)을 확인하세요.
- `make build`와 일반 웹 빌드(`npm --prefix web run build`)는 `web/public/`의 내용을 `web/dist/`로 복사합니다. Git에는 학생용 `web/public/learn/`을 포함하고, 로컬 게임 자료인 `web/public/assets/`와 빌드 결과인 `web/dist/`를 제외합니다. 학생에게는 `make classroom`으로 만든 ZIP을 전달하세요.
- [Apple II 압축 화면](docs/publication.md#선택적-타이틀과-엔딩-자료)을 준비하면 타이틀과 엔딩에 우선 사용합니다. 화면별로 필요한 파일이 없거나 손상됐다면 웹에서는 보조 이미지가 있을 때 이를 사용하고, 나머지는 Rust 엔진에서 그립니다.

## 프로젝트 구조

| 경로 | 역할 |
| --- | --- |
| [crates/pop-core](crates/pop-core/src/lib.rs) | 게임 진행, 물리와 전투, Apple II 화면 처리, 컷신, 오디오 이벤트 |
| [crates/pop-wasm](crates/pop-wasm/src/lib.rs) | Rust 엔진과 브라우저를 연결하는 wasm-bindgen 인터페이스 |
| [crates/pop-assets](crates/pop-assets/src/lib.rs) | 레벨 및 이미지 데이터 검사와 로컬 에셋 준비 |
| [web](web/src/main.ts) | TypeScript, Canvas 2D, Web Audio 기반 브라우저 UI |
| [docs/tech](docs/tech/README.md) | 고등학생용 포팅 수업, 실험실, 원작 기술 문서 |

## 모드와 조작법

상단에서 `Intro`(인트로·자동 시연·에필로그), `Play`(본편 14레벨), `Princess`(컷신 0~8), `Rooms`(15레벨 × 방 24개), `Sprites`(이미지 검사)를 선택합니다. 화면은 `Color NTSC`와 `Mono Green`으로 전환할 수 있습니다.

| 플레이 키 | 동작 |
| --- | --- |
| `Enter` 또는 게임 화면 클릭 | 인트로에서 새 게임 시작, 본편 중간 컷신에서 다음 레벨로 계속 진행 |
| `←` `→` 또는 `A` `D`, `J` `L` | 달리기, 방향 전환, 전투 중 전진과 후퇴 |
| `↑` 또는 `W`, `I` | 점프, 난간 잡기와 오르기, 출구 계단 오르기, 방어 |
| `U` `O` | 왼쪽과 오른쪽 대각선 점프 |
| `↓` 또는 `S`, `K` | 웅크리기, 내려가기, 검 집어넣기 |
| `Shift` 또는 `Z` | 한 걸음 걷기, 매달리기, 포션·검 줍기, 검 다시 뽑기와 공격, 사망 후 재시작 |
| `Space` | 게임을 계속하면서 남은 시간 표시 |
| `Esc` | 일시정지, 다시 누를 때마다 한 프레임 진행. `Space` 또는 `Enter`로 재개 |
| `R` 또는 `Ctrl+A` | 현재 레벨 재시작 |
| `Ctrl+R` | 인트로와 자동 시연으로 복귀 |
| `Ctrl+G` / `Ctrl+L` | 레벨 3부터 브라우저에 저장 / 불러오기 |
| `Ctrl+S` / `Ctrl+N` | 효과음 / 음악 켜기와 끄기 |
| `Ctrl+K` / `Ctrl+J` | 키보드 방향키 선택 / 게임패드 선택과 스틱 중심 보정 |
| `Ctrl+X` / `Ctrl+Y` | 게임패드 좌우 / 상하 방향 반전 |
| `Ctrl+V` | 원본과 이식본 버전 표시. 새 키를 누르거나 창의 버튼을 클릭해 복귀 |

검이 있으면 앞을 가로막는 문이나 벽이 없는 곳에서 경비병 가까이 멈출 때 자동으로 검을 뽑습니다. `↓`로 검을 넣었다면 다시 선 뒤 `Shift`나 `Z`를 눌러 검을 뽑을 수 있습니다. 달리는 중에는 검을 뽑지 않습니다.

포션이나 검 앞에서 `Shift`나 `Z`를 눌러 몸을 숙이기 시작하면 키를 놓아도 줍기를 마칩니다.

### 게임패드

1. 시작할 때 브라우저에서 읽을 수 있는 첫 번째 게임패드를 선택합니다. 연결 후 인식되지 않으면 패드 버튼을 한 번 눌렀다 놓으세요.
2. 스틱에서 손을 뗀 상태에서 `Play`의 `Gamepad / Center` 버튼이나 `Ctrl+J`를 누르세요. 현재 위치가 중심이 되고 두 축의 반전이 해제됩니다. 중심은 화면에 0~70 사이의 값으로 표시됩니다.
3. 첫 번째 스틱으로 움직이고 패드의 첫 두 버튼 중 하나로 행동합니다. 반전은 `Flip X`와 `Flip Y`로 바꿀 수 있습니다. `Keyboard`를 선택해도 패드의 행동 버튼은 사용할 수 있습니다.

장치가 분리되면 키보드로 돌아갑니다. 재연결한 뒤에는 다시 보정하세요. 레벨을 다시 시작해도 설정은 유지되며, 페이지를 새로 열면 장치를 다시 검색합니다. 브라우저가 단축키를 먼저 처리하면 화면의 `Input` 도구 모음을 사용하세요.

### 인트로와 엔딩

- 자동 인트로에서 일반 키나 방향키를 누르거나 화면을 클릭하면 새 게임을 시작합니다. 타이틀 화면과 공주 방의 음악 재생 중에는 `Esc`로 멈추고 다시 `Esc`로 이어서 볼 수 있습니다.
- 컷신에서 음악이 재생되는 동안 인물은 멈추고 횃불과 별, 모래는 계속 움직입니다. 음소거 상태이거나 해당 녹음이 없으면 장면별로 정해진 프레임만큼 진행합니다. 승리 컷신에서도 음소거 설정을 유지합니다.
- 두 번째 타이틀 직후 자동 시연이 시작됩니다. 별도 크레딧 화면은 `Intro`의 `Screen` 목록에서 선택할 수 있습니다. 미리보기에서는 `←`와 `→`로 화면을 탐색합니다.
- 승리 후 컷신을 건너뛰면 에필로그가 나옵니다. 엔딩 마지막에는 궁전이 보이고 화면이 검게 바뀝니다. 이때 `Enter`처럼 키보드의 키를 새로 누르면 인트로로 돌아갑니다. `Shift`만 누르거나 화면을 클릭하면 대기를 유지합니다.

### 본편 음악과 일시정지, 자동 시연

- 본편에서 경고나 계단 음악 등이 재생되면 게임 시계와 인물이 멈추고 횃불만 움직입니다. 해당 녹음이 준비되지 않았거나 효과음 또는 음악이 꺼져 있으면 바로 진행합니다.
- 음악 재생 중 `Esc`를 누르면 음악과 횃불도 멈춥니다. `Esc`나 다른 일반 키를 새로 누르면 음악이 이어집니다. 재생 중에는 재시작·저장·불러오기 단축키가 동작하지 않습니다. `Ctrl+S`나 `Ctrl+N`으로 소리를 끄면 대기가 끝납니다.
- 일시정지 중에는 화면과 시계가 멈춥니다. 일반 키나 게임 단축키를 누르면 해당 키의 기능을 실행하지 않고 재개합니다. 예를 들어 `Ctrl+G`를 한 번 누르면 재개하고 한 번 더 누르면 저장합니다. `Shift`는 행동 버튼이므로 단독으로는 정지를 풀지 않습니다.
- 자동 시연 중 `Enter`, `Space`, 방향키나 글자 키를 누르거나 `Shift`를 누르고 있으면 1레벨에서 새 게임을 시작합니다. 시연을 일시정지했다면 첫 번째 일반 키는 시연을 재개합니다.
- 시연 중 `Ctrl+S`는 효과음만 전환하고 `Ctrl+N`은 음악을 전환한 뒤 새 게임을 시작합니다. `Ctrl+A`는 시연을 다시 시작하고 `Ctrl+R`은 인트로로 돌아갑니다. 저장본을 불러오려면 인트로나 본편에서 `Ctrl+L`을 사용하세요.
- 스틱 이동만으로는 시연이 끝나거나 일시정지가 풀리지 않습니다. 시연 중 장치 선택이나 반전 명령은 설정을 적용한 뒤 새 게임을 시작합니다. `Ctrl+V`는 버전 창을 닫은 뒤 새 게임을 시작합니다.

### 시간과 저장

- 게임 시계는 원본 기준으로 1분을 725프레임으로 셉니다. 브라우저는 초당 12틱으로 실행합니다. 마지막 1분에는 초 단위로 표시하고, 1초가 남으면 안내를 숨깁니다.
- 시간이 남아 있으면 사망 연출 뒤 `Shift`나 `Z`로 재시작할 수 있습니다. 계속하기 문구가 점멸하는 동안에도 입력을 받습니다. 입력이 없으면 타이틀로 돌아갑니다.
- 3레벨의 체크포인트는 현재 게임에서 재시작할 때 유지합니다. 저장본을 불러오면 해당 레벨의 시작 지점에서 기준 체력과 시계를 복원합니다.
- 기존 브라우저 저장본도 열 수 있습니다. 불러올 때만 시간 단위를 환산하고, 다음에 저장할 때 같은 슬롯에 새 형식으로 기록합니다. 구버전에서는 새 형식을 읽을 수 없습니다.

## 기여 및 라이선스

버그를 제보할 때는 실행 환경, 모드, 레벨과 방 번호 또는 컷 번호, 재현 순서를 알려 주세요. 원본 자료나 인증정보가 들어간 파일은 첨부하지 마세요. 버그를 수정했다면 [트러블슈팅 기록 방법](docs/troubleshooting.md#기록-방법)에 따라 원인과 검증 결과를 남겨 주세요.

원작은 Jordan Mechner의 *Prince of Persia* (Apple II, 1989)입니다. 원작 소스, 기술 문서와 PrinceJS 자료의 출처 및 이용 조건은 [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)에 기록합니다. [Cargo.toml](Cargo.toml)의 MIT 표기를 이 자료에 일괄 적용하지 않습니다. 재배포 전에는 [실제로 포함되는 자료](docs/publication.md#소스에-포함된-자료)를 확인하세요.
