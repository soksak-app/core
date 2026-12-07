# 공개 registry

[English](registry.md)

공개 registry는 저장소 `soksak-app/registry`다. 이 저장소는 [registry index](installation.ko.md#registry-index)의 항목마다 파일 하나를 두고, 누구나 pull request로 항목이나 version을 더한다. 검사가 각 pull request를 확인하고, registry 관리자가 검토해 merge하며, `main`으로의 각 push가 애플리케이션의 기본 registry인 `https://soksak-app.github.io/registry/index.json`에 `index.json`을 게시한다([첫 실행](installation.ko.md#첫-실행)).

## 파일

| 경로 | 내용 | 바꾸는 사람 |
| --- | --- | --- |
| `plugins/<id>.json` | index의 plugin 항목 하나 | 항목 저장소의 소유자 |
| `sidecars/<file name>.json` | index의 sidecar 항목 하나 | 항목 저장소의 소유자 |
| `packs/<name>.json` | index의 pack 하나 | registry 관리자 |
| `core.json` | index의 `core`: core release이며 `<platform>-<host>`마다 애플리케이션 번들 zip | registry 관리자 |
| `revoked.json` | index의 `{ plugins, sidecars, core }` | registry 관리자 |
| `.github/`, `scripts/`, `test/`, `CODEOWNERS` | 검사와 workflow | registry 관리자 |

이 파일들이 index의 원천이다. `index.json`은 이 파일들로 `sok registry build`가 만들며([command line](cli.ko.md#release-registry)) commit하지 않는다. `CODEOWNERS`는 관리자만 바꾸는 모든 경로에 registry 관리자를 지정한다. core window check는 `make build-fixture-registry`가 core의 fixture로 만드는 fixture registry를 쓰며([검증 경계](plugin-processes.ko.md#검증-경계)) plugin repository와 공개 index를 읽지 않는다. 공개 registry에는 core 안의 로컬 build가 없다.

## 항목 규칙

plugin이나 sidecar 항목은 [registry index](installation.ko.md#registry-index)와 다음 규칙을 따른다.

- `repository`는 항목의 release를 게시하는 저장소 `https://github.com/<owner>/<repo>`다.
- 모든 `url`은 `repository`의 `<owner>`와 `<repo>`, 그리고 그 항목의 version을 쓴 `https://github.com/<owner>/<repo>/releases/download/v<version>/<file>`이다. `<file>`은 plugin version이면 plugin `@<scope>/<name>`의 `pnpm pack` 파일 `<scope>-<name>-<version>.tgz`, platform의 sidecar release이면 build한 sidecar folder의 `npm pack` 파일 `<file name>-<version>-<platform>.tgz`다([설치](installation.ko.md)).
- `core.json`의 모든 `url`은 `https://github.com/soksak-app/core/releases/download/v<version>/soksak-<version>-<platform>-<host>.<extension>`이며, extension은 platform의 release file 확장자로 `darwin`은 `zip`, `linux`는 `tar.gz`다([애플리케이션 형태](installation.ko.md#애플리케이션-형태)).
- 게시한 index에 있는 version은 바뀌지 않는다. 그 `url`, `sha256`, `engines`, `sidecars`, `protocol`, release는 그대로이며 지워지지 않는다. version은 `revoked.json` 항목으로만 거둔다. 은퇴했고 저장소가 보관 처리되었으며 나열된 어떤 plugin도 의존하지 않는 plugin이나 sidecar는 철회 항목과 함께 registry에서 제거하므로, index는 동작하지 않는 것을 내놓지 않는다.
- plugin id, `package.json`의 plugin 이름, sidecar 이름은 항목 하나에만 속한다.

## 소유자

pull request는 작성자 자신의 항목만 바꾼다. 항목의 `repository`가 작성자의 계정에 속하거나, 작성자가 공개 member인 조직에 속하면(`GET https://api.github.com/orgs/<owner>/public_members/<author>`가 204로 답함) 작성자가 그 항목의 소유자다. 새 항목은 그 소유자에게서 받고, 기존 항목의 변경은 작성자가 base branch의 항목과 pull request의 항목을 모두 소유할 때 받는다.

## 검사

pull request의 검사는 base branch의 script로 pull request의 파일을 데이터로 읽으며, pull request의 파일은 하나도 실행하지 않는다. 다음 경우 파일과 항목을 밝혀 실패한다.

- pull request가 `plugins/`와 `sidecars/`의 항목 파일이 아닌 경로, 곧 관리자만 바꾸는 경로를 바꾼다.
- 파일 이름이 항목과 맞지 않거나 파일이 올바른 JSON이 아니다.
- 항목이 항목 규칙을 어긴다.
- pull request가 더하거나 바꾸는 항목을 작성자가 소유하지 않는다.
- pull request의 registry 전체에서 `sok registry build --previous <게시된 index>`가 실패한다. build가 읽는 모든 release([build](#build))를 https로 읽어 `sha256`과 비교하고, build가 읽는 각 plugin release는 그 항목의 `plugin.json`과 `package.json`을 담아야 한다.
- `revoked.json`이 철회하지 않은 plugin version의 `engines.soksak` 범위가, `core.json`이 올리고 `revoked.json`이 철회하지 않은 가장 새 core version보다 새 core version을 포함한다. 범위는 그 가장 새 core의 범위 규칙으로 읽고, 그 core의 다음 patch, minor, major version으로 검사한다. core release는 자기용 plugin release보다 먼저 게시되므로, 그런 범위는 그 core가 자기 reader로 검사한 적 없는 manifest의 plugin version을 고르게 한다. 그래서 plugin은 core release마다 version을 게시한다. 범위 `^0.0.z`, 또는 합집합 `<range> || <range>`의 그런 부분이 포함하는 뒤의 `0.0` core, 곧 `0.0.z`부터 `0.1.0` 미만의 core는 그런 오류가 아니다. core의 patch release는 호환 release이고, 그 범위는 자기 줄의 뒤 patch release를 의도로 받기 때문이다.

게시는 `main`의 파일에 같은 검사를 실행한다. core version은 설치가 그것에 고르는 plugin을 검사하지 않고 `core.json`에 들어간다. plugin은 새 core와의 호환을 스스로 맞추고 그 core를 위한 version을 release한다. 올라간 core가 manifest나 소스를 거절하는 plugin은 그 core가 그 plugin만 빼고 오류를 보이며([설치된 plugin 제공](installation.ko.md#설치된-plugin-제공)), plugin이 core가 받아들이는 version을 release할 때까지 그렇다. core의 release는 registry를 읽지 않으며, `core.json`이 아직 올리지 않은 게시된 core release는 제공되지 않는다.

## Build

`sok registry build <directory> [--previous <location>]`([명령행](cli.ko.md#release-registry))는 registry 폴더의 `index.json`을 만든다. `<location>`은 이전 게시가 쓴 index의 https: URL 또는 절대 file: URL이며, 공개 registry에서는 `https://soksak-app.github.io/registry/index.json`이다.

- `--previous`가 없으면 build는 첫 build이다. 폴더의 모든 release를 읽고 검사한다. 게시된 index가 없는 registry만 이 build를 실행한다.
- `--previous`가 있으면 build는 이전 index를 [가져오기](installation.ko.md#받기) 규칙으로 읽고 registry index로 검사한다. 없거나, 도달할 수 없거나, JSON이 아니거나, 잘못된 이전 index는 `<location>`을 밝힌 오류로 build를 실패시킨다. 그러면 build는 아무것도 쓰지 않으며, 첫 build로 물러서지 않는다.
- 이전 index가 같은 release를 나열하면 그 release는 이월된다. plugin version은 이전 index가 같은 plugin `id`, `package`, `name`, `repository`와 같은 version 기록(`version`, `release`, `engines`, `sidecars`)을 가질 때 이월된다. sidecar release의 platform별 release는 이전 index가 같은 sidecar `name`, `repository`, 같은 `version`과 `protocol`, 그 platform의 같은 release를 가질 때 이월된다. core release의 key별 release는 이전 index가 같은 core `version`과 그 key의 같은 release를 나열할 때 이월된다. release는 `url`과 `sha256`이 같으면 같은 것이다.
- 이월된 release는 읽지 않는다. 그 `sha256`은 이전 build가 검사한 hash이며, 나열된 version은 바뀌지 않는다([항목 규칙](#항목-규칙)).
- 그 밖의 release는 [검사](#검사)와 같이 읽고 검사한다. 새 release이거나, 기록된 사실이 바뀐 release이다.
- 모든 항목은 여전히 검증되며, index는 전체로 검사되어 한 번에 쓰인다. 각 plugin version은 index의 `plugins`에 plugin 의존을 기록한다([registry index](installation.ko.md#registry-index)). 읽은 release는 그 `plugin.json`의 의존을 기록하고, 이월된 version은 이전 index의 `plugins`를 유지한다. 읽었거나 이월된 모든 plugin version은 같은 의존 검사로 나열된 version과 대조되므로, 의존이 나열된 version을 갖지 못하는 이월된 version은 build를 실패시킨다.
- 가장 새로 나열된 version을 build가 읽을 때 각 plugin 항목의 `maker`와 `categories`는 그 `plugin.json`에서 받는다. 이월된 version은 이전 index의 값을 유지한다. `updated`는 가장 새 version을 처음 나열한 build의 UTC 날짜이며, 이월된 version은 이전 index의 `updated`를 유지한다.
- 각 plugin 항목의 `installs`는 그 나열된 version들이 가리키는 파일에 GitHub가 보고하는 `download_count`의 합이다. 각 version의 파일은 `release.url`의 파일 이름과 같은 이름을 가진 파일이다. build는 `repository`의 `<owner>`와 `<repo>`에 대해 `https://api.github.com/repos/<owner>/<repo>/releases?per_page=100`의 모든 page를 빈 page가 나올 때까지 읽으며, `GITHUB_TOKEN` 환경 변수가 있으면 `Authorization: Bearer <GITHUB_TOKEN>`을 보낸다. 나열된 version은 build가 읽든 이월하든 모두 센다. 요청이 실패하거나, 응답이 200이 아니거나, 본문이 release 목록 JSON이 아니거나, `release.url`의 파일 이름과 같은 파일을 가진 release가 저장소에 없으면 build는 `plugin <id>: installs: <원인>`으로 실패하고, 아무것도 쓰지 않는다. 원인은 읽은 곳을 밝힌다. `<address>`는 build가 읽은 releases 주소 `<API>/repos/<owner>/<repo>/releases`이고, 읽기 실패는 `<address>?per_page=100&page=<n>: the request failed: <이유>`, `<address>?per_page=100&page=<n> answered <status>`, `<address>?per_page=100&page=<n>: the releases response is not a JSON list of releases: <이유>`이며, 없는 파일은 `no release of <repository> holds <file>: <address> listed <releases> releases with <files> files`다. 두 수는 모든 page가 나열한 release 수와 서로 다른 파일 이름 수다. 읽지 못한 수를 0이나 이전 수로 대신 쓰지 않는다.
- GitHub API 주소는 `https://api.github.com`이며, `SOK_GITHUB_API` 환경 변수가 있으면 그 주소다. `sok` 시험, 검사의 fixture registry, `sok-test-app`의 check registry([plugin의 창 검사](plugins.ko.md#plugin의-창-검사))는 이를 자기 registry 폴더의 release 파일을 나열하는 로컬 서버로 바꾼다. 그 수는 시험 데이터이며 게시된 plugin의 설치 수가 아니고, 그 build는 GitHub 주소를 읽지 않는다.
- `format`이 4가 아니거나, plugin 항목에 `maker`, `categories`, `updated`, `installs`가 없거나, plugin version에 `plugins`가 없는 이전 index는 `<location>`을 밝힌 오류로 build를 실패시킨다. 그러므로 형식 4의 게시는 `--previous` 없이 한 번의 첫 build를 실행하고, 이후 build는 그 build가 게시한 index를 넘긴다.

## Merge와 게시

- `validate.yml`은 `pull_request`에서 읽기 권한만으로 검사를 실행하므로, 관리자는 그 결과와 함께 pull request를 검토한다.
- registry 관리자는 검사가 통과하고 검토를 마친 pull request를 merge한다.
- `publish.yml`은 `main`으로의 각 push에서 index를 게시한다. 게시된 index를 `--previous`로 하여 `sok registry build --previous`로 `index.json`을 만들고 upload가 돌려준 artifact id로 GitHub Pages에 배포한다. 이름으로 artifact를 찾으면 run의 artifact 목록을 읽는데, 그 목록은 1초 안에 finalize된 artifact에는 비어 있고 다시 실행한 뒤에는 둘을 담는다. 그래서 배포는 이름으로 artifact를 찾지 않고, workflow를 다시 실행해도 다시 배포된다.

검사와 게시의 `sok`은 workflow가 지정한 core release의 `sok`이다.

## soksak component의 release

soksak plugin과 sidecar는 registry 관리자가 관리한다. 저장소가 release를 게시한 뒤, 관리자는 registry의 `scripts/add-version.mjs`로 새 version을 항목에 쓰고 그 항목 파일을 `main`에 push하며, 그 push가 게시한다. release가 항목과 맞지 않으면 게시가 실패한다.
