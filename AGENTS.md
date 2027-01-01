# rpop 세션별 작업 지침

- 초등학생이 원작의 제작 원리를 관찰하고 자신의 게임을 만들도록 돕는다. [수업 가이드](docs/learning.md)에서 쓰는 메뉴, 관찰 예시, 규칙을 바꾸면 학생용 설명과 활동지도 함께 확인한다. 학생용 실습은 원작 자료나 서버 없이 열 수 있도록 유지한다.
- [고등학생용 포팅 수업](docs/tech/README.md)은 Apple II 어셈블리와 Rust 이식본을 비교한다. 문 높이 조건을 바꾸면 관계도, 오프라인 실험실, `gate.rs`의 테스트와 교사용 풀이가 실제 코드와 맞는지 함께 확인한다.
- 버그를 조사하거나 관련 코드를 수정하기 전에 [트러블슈팅 색인](docs/troubleshooting.md)에서 증상과 모듈을 찾는다. 관련 항목의 재현 순서와 정상 동작을 먼저 확인한다.
- 인물 합성을 수정할 때는 인물이 없는 장면과 인물이 겹치는 장면을 모두 확인한다. 공주 방은 [TS-001](docs/troubleshooting.md#ts-001-공주-방-컷신)의 컷 6부터 확인한다.
- 버그 수정과 함께 [기록 방법](docs/troubleshooting.md#기록-방법)에 따라 원인, 수정 내용, 회귀 검사와 미확인 범위를 갱신한다. 같은 원인이 재발하면 기존 번호에 이력을 남긴다.
- Apple II 자료 없이 실행한 검사와 원본을 사용한 검사를 구분한다. [원작 기술 문서](docs/tech/popsource.pdf)와 [PrinceJS 보조 자료 6개](THIRD_PARTY_LICENSES.md#포함-파일과-쓰임)를 저장소에 포함하고 Apple II 원작 게임 파일과 생성한 에셋은 Git에서 제외한다. [Pages 배포](docs/publication.md#github-pages-배포)는 `make pages`에서 검증한 `web/dist-pages/`만 사용한다.
- 원작이나 외부 자료의 출처, 버전, 사용 범위가 바뀌면 [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)에 반영한다. 패키지의 라이선스와 개별 게임 자료의 이용 조건을 구분한다.
