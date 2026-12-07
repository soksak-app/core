# 앱과 부품의 로컬 개발

[English](local-development.md)

core, 플러그인, sidecar는 릴리즈하기 전에 로컬 빌드로 개발하고 일회용 앱 인스턴스에서 증명한다. 릴리즈한 것은 설치되면 정해진 자리에
들어간다. 로컬 개발은 각 부품을 로컬 소스에서 빌드하고, 그 결과를 인스턴스의 그 자리에 바로 넣는다. 파일, 구조, 기록은 같은 버전을 설치했을
때 남는 것과 같다. 그래서 인스턴스는 설치했을 때 실행될 것을 실행한다. 로컬 registry index나 `file:` 릴리즈로 설치를 대신하지 않는다.

빌드의 의존성은 여전히 [로컬 개발 연결](install.ko.md#로컬-개발-연결)대로 연결한다. 이 문서는 인스턴스가 빌드한 부품을 읽는 자리에 대한
것이다.

## 설치 자리

`<설정 폴더>`는 앱에 `--config-dir`로 주는 폴더다. 일회용 인스턴스마다 자기 폴더가 있다. 사람이 쓰는 앱의 설정은 쓰지 않는다.

| 부품 | 빌드 결과 | 설치 자리 | 기록 |
| --- | --- | --- | --- |
| core (mygo) | `make build-mygo`: `target/debug/sok-mygo.app` | 인스턴스가 시작하는 앱 번들 | 없음 |
| 플러그인 | 플러그인의 `pnpm pack` | `<설정 폴더>/plugins/<id>/<버전>/`: 팩의 `package/` 항목. 폴더 mode는 0700 | `<설정 폴더>/plugins/installed.json`의 `plugins` 항목 |
| sidecar | 빌드한 sidecar 폴더의 `npm pack`(`make release`) | `<설정 폴더>/sidecars/<파일 이름>/<버전>/<플랫폼>/`: mode를 지킨 `package/` 항목. 폴더 mode는 0700 | `<설정 폴더>/plugins/installed.json`의 `sidecars` 항목 |

`<파일 이름>`은 sidecar 이름에서 `@`를 빼고 `/`를 `-`로 바꾼 것이다. 예를 들어 `soksak-sidecar-vt-alacritty`다
([설치 구조](../spec/installation.ko.md#설치-배치)). 쓰는 버전의 폴더만 남긴다.

`plugins/installed.json`은 [설치 구조](../spec/installation.ko.md#설치-배치)의 파일이고, 설치기가 쓰는 대로 쓴다. 두 칸
들여쓰기 JSON에 마지막 줄바꿈이 있고, plugins와 sidecars는 key 순서로 정렬한다. 각 플러그인은 `{version, path, enabled, sidecars}`이고
`sidecars`는 그 `plugin.json`의 sidecar 범위다. 설치된 플러그인이 이름을 대는 sidecar마다 `{version, path}`가 있다:

```json
{
  "format": 3,
  "plugins": {
    "terminal": {
      "version": "0.0.67",
      "path": "plugins/terminal/0.0.67",
      "enabled": true,
      "sidecars": {
        "@soksak/sidecar-vt-alacritty": "^0.0.54"
      }
    }
  },
  "sidecars": {
    "@soksak/sidecar-vt-alacritty": {
      "version": "0.0.54",
      "path": "sidecars/soksak-sidecar-vt-alacritty/0.0.54/darwin-arm64"
    }
  }
}
```

인스턴스에는 `plugins/registry.json`이 없다. registry를 정하지 않았으므로 시작할 때 index를 읽지 않고 플러그인을 업데이트하지 않는다
([시작 때 업데이트](../spec/installation.ko.md#시작-때-업데이트)). 설정 탭은 최신 버전을 보이지 않는다. `installed.json`이 있으면
starter 작업이 없다([첫 실행](../spec/installation.ko.md#첫-실행)).

### core의 플러그인 API

mygo 실행 파일 `Contents/MacOS/sok-mygo`는 frontend를 `go:embed`로 담는다([frontend와 실행 파일](../spec/hosts.ko.md#프런트엔드와-실행-파일)).
view import map이 `soksak://core/`로 부르는 core root이고, 플러그인 API는 `soksak://core/modules/@soksak/plugin-api/`에 있다
(`index.js`, `view.js`, `ui.js`, `screen-hash.js`와 이들이 가져오는 모듈). 번들에는 이것의 파일이 따로 없다. 같은 바이트를 파일로
가진 것은 그 번들을 만든 빌드의 staging 폴더 `apps/mygo/src/frontend/`이고, 플러그인 API는
`apps/mygo/src/frontend/modules/@soksak/plugin-api/`에 있다. 실행할 core의 플러그인 API가 필요한 플러그인의 테스트와 타입 검사는 번들과
함께 떠 둔 그 staging 폴더의 사본에서 읽는다. 사본의 모든 파일이 실행 파일 안에 바이트 그대로 있는지 검사해서 사본을 번들에 묶는다.

## 실행 중인 인스턴스가 새 빌드를 받는 법

| 부품 | 인스턴스에 필요한 것 | 이유 |
| --- | --- | --- |
| 플러그인, sidecar 기록이 같음 | 창마다 `host.window.reload` | 호스트는 요청마다 `installed.json`과 플러그인 파일을 읽고, 다시 읽기가 workbench를 다시 시작한다([변경 적용](../spec/installation.ko.md#변경-적용)) |
| sidecar 기록이 바뀌는 플러그인 | 앱을 끝내고 다시 시작 | 호스트는 시작할 때와 자기 플러그인 작업 뒤에 sidecar를 선언한다([설치된 플러그인 제공](../spec/installation.ko.md#설치된-plugin-제공)). 직접 쓴 `installed.json`은 그런 작업이 아니다 |
| sidecar(persistent) | service 프로세스를 SIGTERM으로 끝낸다 | 호스트는 끊긴 연결을 살리고, 죽은 service는 `installed.json`이 기록한 실행 파일로 다시 띄운다([service transport](../spec/persistent-services.ko.md#종료와-복구)). 그 service의 session은 끝나고, 터미널 탭마다 새 session을 시작한다 |
| core | `host.quit`, 빌드, 같은 `--config-dir`로 시작 | 빌드는 프로세스가 실행 중인 번들을 바꾼다. quit은 persistent service를 남긴다. 창은 홈에서 시작하므로 `core.project.open`으로 프로젝트를 다시 열면 그 배치가 돌아온다 |

플러그인이나 sidecar의 새 폴더는 rename 한 번으로 옛 폴더를 바꾼다. 그래서 실행 중인 프로세스는 자기가 연 파일을 그대로 쓴다. quit 뒤에도
남는 sidecar service는 끝날 때까지 옛 실행 파일을 실행한다. 그래서 새 sidecar 빌드는 앱이 실행 중이든 아니든 그 service를 끝낸다. 같은
버전의 빌드는 버전이 바뀌지 않으므로 `host.sidecars`에 `outdated`로 나오지 않는다.

## 인스턴스 검사

- 실행 중인 앱: `endpoint.json`이 가리키는 실행 파일이 실행 중인 프로세스이고, 그 sha256이 빌드의 sha256이며, 프로세스가 그 inode의 파일을
  매핑하고, staging core root의 모든 파일이 실행 파일 안에 있다.
- 설치 구조: 같은 팩을 설치기로 빈 설정 폴더에 설치한다(임시 index의 `sok registry use`와 플러그인마다 `sok plugin install`).
  `plugins/installed.json`은 바이트가 같고, `plugins/`와 `sidecars/`는 경로, mode, 크기, sha256이 같다. 그 폴더에만 있는 다른 파일은
  `plugins/registry.json` 하나다.
- 실행 중인 sidecar: service 프로세스가 설치된 실행 파일(같은 inode)을 실행하고, 그 sha256이 빌드의 sha256이다.
- 창: `diagnostics.window.draw-covered`를 켠 채로 찍는 still capture. 가려진 창은 image region을 그리지 않기 때문이다.

## 인스턴스가 남기는 기록

인스턴스에서 띄운 에이전트 CLI는 사람의 홈에 쓴다: 프로젝트 폴더에 대한 `~/.claude.json`의 `projects` key, `~/.claude/projects/<폴더>`,
`~/.claude/session-env/<session>`, `~/.claude/tasks/session-<session의 앞 여덟 글자>`, `~/.codex/config.toml`의
`[projects."<폴더>"]`. 인스턴스를 없앨 때는 백업한 다음, 그 임시 프로젝트 폴더의 기록과 그 인스턴스의 `projects.json`이 그 폴더에 기록한
session의 기록만 지운다.
