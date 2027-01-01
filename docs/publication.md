# GitHub 공개 범위와 배포 절차

[공개 저장소](https://github.com/edwardkim/rpop)에는 소스와 기술 문서 PDF, PrinceJS의 보조 그래픽과 오디오 파일을 포함합니다. [GitHub Pages](https://edwardkim.github.io/rpop/)에서는 Apple II 이미지와 레벨에 이 보조 자료를 더해 제공합니다. 원작과 외부 자료의 권리 고지 및 별도 허락의 확인 범위는 [THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md)에 기록합니다.

## GitHub Pages 배포

저장소의 **Settings → Pages → Source**는 **GitHub Actions**로 설정합니다. [워크플로](../.github/workflows/ci.yml)는 푸시, 풀 리퀘스트와 수동 실행에서 다음 순서로 진행합니다.

1. Git에 포함된 파일을 검사하고 Apple II 원본 파일 없이 Rust 코드와 테스트를 확인합니다.
2. [원작 저장소의 고정 커밋](https://github.com/jmechner/Prince-of-Persia-Apple-II/tree/25243550b6e1d035d7b51b5d7e5114a83ebcb5c0)에서 이미지 표 16개, 레벨 15개와 공주 방 배경용 `PAC.HG`, `PAC.SS4`를 선택해 받습니다.
3. `make web-install`과 `make pages`로 릴리스 WASM, 웹 앱, 어린이 게임 교실과 게임 자료를 `web/dist-pages/`에 만듭니다. [PrinceJS 보조 자료 6개](../THIRD_PARTY_LICENSES.md#포함-파일과-쓰임)는 저장소의 `third_party/princejs/`에서 `assets/title/`과 `assets/audio/`로 복사합니다. [변환 스크립트](../scripts/prepare_audio.mjs)가 두 OGG 녹음을 MP3로도 저장하고 디코딩을 검사합니다. 기술 문서 PDF와 로컬 `web/dist/`는 제외합니다. 웹 테스트와 [배포 파일 검사](../scripts/check_pages.mjs)를 실행합니다.
4. 기본 브랜치에 푸시하거나 그 브랜치에서 수동 실행한 경우에만 검사한 폴더를 [업로드](https://github.com/actions/upload-pages-artifact/commit/184611a949513b20f61dfa428290541c8711cfdf)하고 [배포](https://github.com/actions/deploy-pages/commit/368f82528645a54fb793d4d04e342629a3f51346)합니다. 배포 작업에만 `pages: write`와 `id-token: write` 권한을 부여합니다.

CI는 `ffmpeg`가 없으면 설치합니다. 로컬 빌드는 `libmp3lame`을 지원하는 FFmpeg가 필요합니다. 실행 경로는 `FFMPEG=/path/to/ffmpeg make pages`로 지정할 수 있습니다. 브라우저는 OGG 지원 여부에 따라 첫 형식을 고르고, 다운로드나 디코딩에 실패한 녹음만 다른 형식으로 다시 시도합니다.

배포 결과는 [Actions 실행 기록](https://github.com/edwardkim/rpop/actions)에서 확인합니다. 배포 주소를 열어 인트로와 음악이 함께 시작되는지 확인합니다. [자동 재생이 제한된 브라우저](https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Autoplay)에서는 기본 버튼 **소리 켜고 시작**과 음소거를 각각 확인합니다. 인트로에서 `Play` 또는 `Enter`로 본편에 들어가 이동 키와 어린이 게임 교실 링크를 시험합니다.

## 2027-01-01 공개 후보 점검

Apple II 이미지 표와 레벨 파일, 빌드 산출물은 Git에서 제외합니다. 기술 문서 PDF와 원작·외부 자료의 재배포 근거, 자체 코드의 MIT 적용 범위는 별도로 확인할 항목입니다.

| 범위 | 확인 결과 | 공개 전 조치 |
| --- | --- | --- |
| 원작 기술 문서 | [popsource.pdf](tech/popsource.pdf) 28쪽을 저장소에 포함합니다. 빌드와 테스트에는 필요하지 않으며 학생용 ZIP에서는 제외합니다. | [표지의 권리 고지와 출처](../THIRD_PARTY_LICENSES.md#원작-기술-문서와-제작-기록)를 참고해 PDF의 재배포 허용 범위를 확인합니다. |
| PrinceJS 보조 자료 | [그래픽과 오디오](../third_party/princejs/) 6개를 Git과 Pages에 포함합니다. 어린이 게임 교실 ZIP에서는 제외합니다. | [출처와 이용 조건](../THIRD_PARTY_LICENSES.md#princejs-그래픽과-오디오)에서 패키지의 ISC 표기와 MS-DOS판 자료의 권리 범위를 구분합니다. |
| 어린이 게임 교실 | [실습 폴더](../web/public/learn/index.html)의 HTML 2개, CSS 1개, JS 3개만으로 수업을 진행할 수 있습니다. `make classroom`의 ZIP에 이 6개 파일만 들어 있음을 확인했습니다. | 학생용으로 먼저 공유할 경우 이 폴더와 [수업 가이드](learning.md)의 적용 조건을 정하고, 이식본 없이 배포한다면 가이드의 소스 링크와 실행 경로를 조정합니다. |
| 고등학생용 포팅 수업 | [docs/tech](tech/README.md)에 수업 문서 3개, 관계도, HTML 실험실, Rust 예제를 둡니다. 어린이 게임 교실 ZIP에서는 제외합니다. | [원작 사용 범위](../THIRD_PARTY_LICENSES.md#rpop에서-사용한-범위)에서 인용한 명령과 실습 예제의 출처 및 이용 조건을 확인합니다. |
| 원작 이식본 | Rust의 원본 명령·프레임·시연 데이터, 타이틀 문구와 웹 합성음 데이터가 소스에 남습니다. | [자료별 표](#소스에-포함된-자료)에 따라 작성 출처와 허용 범위를 확인합니다. 근거가 없는 자료는 공개 범위에서 분리하고, 분리한 상태로 다시 빌드하고 검사합니다. |
| 라이선스 | Cargo의 세 크레이트는 `MIT`를 상속하지만 루트에 `LICENSE` 파일이 없습니다. WASM 빌드도 이 차이를 알립니다. | 자체 코드·문서·학생 실습의 권리자와 배포 조건을 정하고, 제삼자 자료의 예외 및 출처와 함께 명시합니다. [GitHub 라이선스 안내](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/licensing-a-repository) |
| 로컬 빌드 | 이 작업 환경의 `web/dist/`에는 실제 이미지, 레벨, 음원도 있습니다. | 이 폴더를 Pages, Releases 또는 수업 자료로 올리지 않습니다. 학생용 ZIP과 게임 빌드를 구분합니다. |

### 파일과 실행 검사

- [첫 공개 커밋](https://github.com/edwardkim/rpop/commit/2e1bc4c11d7aefd136d32781cc21b45ed7092aee)에는 텍스트 파일 120개와 기술 문서 PDF 1개로 총 121개 파일이 들어 있었습니다. 이후 추가한 PrinceJS 자료 6개는 이 집계에서 제외됩니다.
- Pages 배포를 추가하기 전 임시 Git 저장소에서 `make check-repo`, `git diff --cached --check`, `make check-rust`, `make check-web`을 확인했습니다. 당시 Rust 241개와 웹 62개 검사가 통과했고 원본 자료가 필요한 38개는 로컬에서 별도로 통과했습니다.

### 의존성 점검 범위

검사일 기준 [npm 잠금 파일](../web/package-lock.json)의 65개 항목은 모두 개발용입니다. 플랫폼별 선택 패키지를 포함해 고정 버전을 NPMScan으로 [OSV](https://osv.dev/docs/)와 대조했고 해당 버전의 알려진 취약점은 보고되지 않았습니다. 아래는 설치 동작과 유지보수 관련 관찰입니다.

| 패키지 | 확인한 신호 | 권장 확인 사항 |
| --- | --- | --- |
| [esbuild 0.25.12](https://npmscan.com/package/esbuild) | 설치 후 스크립트에 하위 프로세스 실행과 네트워크 접근 코드가 있습니다. | 잠금 파일을 유지하고 설치 환경에서 필요한 실행 권한을 확인합니다. 이번 설치는 로컬 캐시로 완료했습니다. |
| [fsevents 2.3.3](https://npmscan.com/package/fsevents) | macOS 선택 의존성입니다. 설치 스크립트가 있으며 최근 게시 활동이 적습니다. | macOS에서 사용할 때 설치 결과와 상위 의존성의 변경을 확인합니다. |
| [picocolors 1.1.1](https://npmscan.com/package/picocolors) | 최근 게시 활동이 적습니다. | 상위 도구를 갱신할 때 함께 확인합니다. |

[Cargo.lock](../Cargo.lock)의 외부 패키지 12개를 [RustSec 패키지 목록](https://rustsec.org/packages/)과 이름으로 대조했습니다. 목록에 있는 `bumpalo`의 고정 버전 3.20.4는 [RUSTSEC-2020-0006](https://rustsec.org/advisories/RUSTSEC-2020-0006.html)과 [RUSTSEC-2022-0078](https://rustsec.org/advisories/RUSTSEC-2022-0078.html)의 수정 범위에 포함됩니다. 잠금 파일이 바뀌거나 공개 시점이 달라지면 다시 확인합니다.

## 소스에 포함된 자료

아래 파일은 외부 에셋을 모두 제외해도 Git에 남습니다. [원작자의 권리 안내](../THIRD_PARTY_LICENSES.md#prince-of-persia-apple-ii-원작)와 [원본 모듈 대응표](architecture.md)를 함께 확인하세요. 표는 우선 확인할 예시이며 전체 권리 검토를 대신하지 않습니다.

| 소스 | 확인할 내용 |
| --- | --- |
| [anim/seqtable.rs](../crates/pop-core/src/anim/seqtable.rs) | `SEQ_BYTES`에 있는 원본 애니메이션 명령 전체 2,546바이트. [대조 검사](../crates/pop-assets/tests/checks/sequences.rs) |
| [anim/framedef.rs](../crates/pop-core/src/anim/framedef.rs) | 등장인물 프레임 365개와 검 프레임 50개의 정의 |
| [demo.rs](../crates/pop-core/src/demo.rs) | 원본 자동 시연 및 캐릭터 입력 기록 |
| [render/bgdata.rs](../crates/pop-core/src/render/bgdata.rs), [render/hud.rs](../crates/pop-core/src/render/hud.rs), [combat/mod.rs](../crates/pop-core/src/combat/mod.rs) | 배경, 화면 표시 및 전투 관련 표 |
| [cutscene.rs](../crates/pop-core/src/cutscene.rs), [timer.rs](../crates/pop-core/src/timer.rs), [video/tables.rs](../crates/pop-core/src/video/tables.rs) | 장면별 배치·진행 순서, 시간 및 화면 마스크 표의 출처와 사용 범위 |
| [title.rs](../crates/pop-core/src/title.rs) | 압축 화면을 쓰지 않을 때 `draw_dhgr_text_lines`가 표시하는 프롤로그·크레딧·엔딩 문구 |
| [web/src/audio.ts](../web/src/audio.ts) | 외부 녹음을 제외해도 `playFallback`에 음높이와 길이 등 합성 데이터가 남습니다. 작성 출처와 원곡과의 관계는 확인하지 못했습니다. |
| [web/index.html](../web/index.html) | 버전 창의 원작 제목과 버전·날짜 표기는 `VERSION.S`의 첫 줄을 사용한다. 이식본 버전은 Cargo에서 읽는다. |

루트 [Cargo.toml](../Cargo.toml)의 MIT 표기를 세 크레이트가 상속합니다. 저장소 전체의 라이선스 문구를 확정하기 전에 자체 작성 코드의 권리자와 적용 범위, 원작에서 가져온 자료를 소스 형태로 공개할 수 있는 근거를 각각 확인하세요. 확인되지 않은 자료는 공개 대상에서 분리할 수 있는지 검토하세요.

## Git에서 제외하는 자료

| 경로 | 용도 |
| --- | --- |
| `reference/Prince-of-Persia-Apple-II/01 POP Source/{Images,Levels}/` | 로컬 통합 테스트와 Pages용 이미지 표 및 레벨 준비 |
| `reference/Prince-of-Persia-Apple-II/01 POP Source/Source/{SEQTABLE.S,SEQDATA.S}` | 애니메이션 명령 대조. `Source/` 디렉터리가 없으면 `make test-assets`가 이 검사만 건너뜁니다. |
| `reference/Prince-of-Persia-Apple-II/04 Support/DRAZ/SS/{PAC.HG,PAC.SS4}` | 로컬 및 Pages의 공주 방 배경 합성 |
| `reference/Prince-of-Persia-Apple-II/01 POP Source/Screens/` | 선택적 타이틀·엔딩 화면과 공주 방 자료 |
| `reference/PrinceJS/src/assets/` | 로컬 원본 보관 경로. Pages는 Git에 포함된 `third_party/princejs/`의 사본을 사용합니다. |
| `web/public/assets/`, `web/dist/` | 로컬에서 준비한 에셋과 이를 포함할 수 있는 웹 빌드 결과물 |
| `web/dist-pages/` | Pages에 업로드하는 전용 빌드 결과물 |
| `target/`, `web/src/pkg/`, `web/node_modules/` | 빌드 산출물과 설치한 웹 의존성 |

[PrinceJS의 패키지 표기와 에셋의 이용 조건](../THIRD_PARTY_LICENSES.md#princejs-그래픽과-오디오)을 구분해 확인하세요.

### 공주 방 배경

`04 Support/DRAZ/IP/PAC.PROOM`에는 공주와 재상이 이미 그려져 있습니다. 이 파일을 배경으로 쓰면 움직이는 인물 뒤에 두 사람이 계속 남습니다.

[준비 도구](../crates/pop-assets/src/lib.rs)의 `stage-pages`는 인물이 없는 `04 Support/DRAZ/SS/PAC.HG`에 같은 폴더의 `PAC.SS4`에서 가져온 바닥을 덧대어 모래시계 자리를 비웁니다. 완성한 배경 하나를 `web/dist-pages/assets/screens/PAC.PROOM`에 저장합니다. 게임이 장면에 따라 모래시계와 인물을 그립니다.

로컬 빌드와 통합 테스트는 `01 POP Source/Screens/PAC.PROOM`이 있으면 해당 파일을 우선 사용합니다. `make stage-assets`의 배경 출력 경로는 `web/public/assets/screens/PAC.PROOM`입니다.

### 선택적 타이틀과 엔딩 자료

아래 7개 파일명은 `MASTER.S`의 화면 이름에 맞춰 프로젝트에서 정한 로컬 입력 규칙입니다. 해당 압축 자료가 없어도 빌드와 게임 실행이 가능합니다.

| 파일 | 쓰임 |
| --- | --- |
| `PAC.SPLASH` | 타이틀의 기본 궁전과 엔딩의 마지막 궁전 |
| `DEL.PRESENTS`, `DEL.BYLINE`, `DEL.TITLE` | 각각 배급사, 제작자, 제목을 기본 궁전에 덧그리는 데이터 |
| `PAC.PROLOG`, `PAC.SUMUP`, `PAC.EPILOG` | 첫 프롤로그, 두 번째 프롤로그, 승리 후 에필로그 전체 화면 |

사용 권한이 있는 파일을 `01 POP Source/Screens/`에 놓고 `make stage-assets`를 실행하면 됩니다. [준비 도구](../crates/pop-assets/src/lib.rs)는 위 7개 파일을 이름별로 찾고, 해당 이름이 없으면 `04 Support/DRAZ/IP/`를 확인합니다. 파일은 `web/public/assets/screens/`로 복사되며 목록은 `manifest.json`의 `screens`에 기록됩니다.

Git 게시 검사에서는 이 파일명과 로컬 자료 경로를 모두 제외 대상으로 처리합니다. 이미 준비된 파일이 웹 배포 결과물에 포함될 수 있으므로 공개 전에는 별도로 확인하세요.

## 커밋 전 점검

원작이나 외부 자료를 추가하거나 기준 버전을 바꿀 때는 [제삼자 라이선스 파일](../THIRD_PARTY_LICENSES.md)의 출처, 원문 링크, 적용 범위와 실제 포함 여부를 함께 갱신합니다. 별도 허락을 받은 경우에는 적용 대상과 허용된 배포 범위를 명시합니다.

저장소 루트에서 Git, Python 3, GNU Make로 실행합니다.

```sh
make check-repo
make check-rust
git status --short --untracked-files=all
git diff --cached --stat
git diff --cached --check
```

- `make check-repo`는 Git 인덱스와 작업 폴더의 게시 후보를 검사합니다. 강제로 추가한 무시 파일, 대표적인 원본 파일명, 일부 토큰과 개인키 패턴을 확인합니다. `popsource.pdf`의 파일명 예외는 `docs/tech/popsource.pdf`에만 적용합니다. `third_party/princejs/`에서는 지정된 여섯 경로와 SHA-256이 모두 일치해야 합니다. 검사 결과에는 파일명과 사유만 표시합니다.
- `git diff --cached`는 스테이징한 내용만 보여 줍니다. 첫 커밋 전에 실제 파일 목록과 변경 내용을 직접 검토하고 Git 작성자 이름과 이메일도 확인하세요. 자동 검사는 과거 커밋, 외부 서비스의 권한, 파일의 배포 권리까지 확인하지 않습니다.
- Pages 배포 전에는 `node scripts/check_pages.mjs`로 전용 빌드 결과물을 점검합니다. 로컬 빌드나 압축 파일을 업로드 대상에 추가하지 않습니다.
