# 에이전트 세션 표면 계획

상태: 방향 승인. 아래 부분은 main 줄에서 개발하고, 증명되는 대로 들어간다. 단일 작업 체크리스트는 [기능](../features.ko.md)에 있다. 이 계획은 미완료 작업을 설명하며, 반영한 계약은 명세에 둔다.

## 이유

에이전트 CLI(claude, codex)는 터미널 탭에서 돌고, 탭 오버레이는 같은 세션을 탭 위에 GUI로 보여 준다. GUI는 세션 파일을 읽고, 실시간 상자는 화면에서 읽고, 모든 입력은 터미널로 보낸다. 뷰는 core의 컴포넌트와 테마 토큰으로 그린다. 관련 플러그인과 sidecar의 기다림은 모두 이벤트나 구독이다. 시간은 경과 시간, 멈춤 감지 heartbeat, 커서 깜박임처럼 다른 무엇으로도 상태를 알 수 없을 때만 입력으로 쓴다.

## 부분

| 항목 | 계약 | 상태 |
| --- | --- | --- |
| F1865 | 뷰 컴포넌트 키트 `@soksak/plugin-api/ui` | main에 있음 |
| F1867 | 뷰에 모든 테마 토큰 | main에 있음 |
| F1870 | signal 기록에 명령줄 없음 | main에 있음 |
| F1868 | surface 표시 방식 `tab`과 `modal`, 모달 대기열, `core.url.open {url, target?}`, `sok open`, 키트 `Link` | 커밋됨, 다음에 들어감 |
| F1869 | 숨은 탭이 프로그램 상태를 유지, `core.tab.read {tab}` | 앱 인스턴스에서 증명됨 |
| F1876 이후 | owned session과 숨은 탭의 프로그램 상태 규칙 하나, 숨은 탭의 activity | 진행 중 |
| F1873 | owned session의 화면 이벤트: sidecar에 `{operation: "watch", session, enabled}`, 소유자에게 `session.screen`, 뷰에 `runtime.session.watch` | 계약 작성됨, 구현 진행 중 |
| F1872 | 빈 카드 본문이 비어 있음을 알리고 `core.card.empty-add {card}`를 제공 | 앱 인스턴스에서 증명됨, 검사 진행 중 |
| F1871 | 언어마다 파일 감시 라이브러리 하나 위의 `runtime.files.watch(paths, listener, {recursive})` | 계획됨 |
| F1874 | 제품 코드의 모든 타이머가 이유를 밝힘 | 커밋됨, 다음에 들어감 |
| F1882 | Windows의 활성화가 `EVENT_SYSTEM_FOREGROUND`를 기다림 | 커밋됨, 다음에 들어감 |
| F1875 | 테스트 시간 상한을 그 작업에 맞춤 | 진행 중 |

## 파일 감시: 언어마다 라이브러리 하나

지금은 네 곳이 파일을 각자 감시한다. Go host(fsnotify), Rust host(자체 kqueue), sidecar-files(자체 kqueue와 inotify), sidecar-vt(notify 8.2)다. notify 8.2의 FSEvents 감시기는 하위 폴더 파일에 덧붙인 내용을 놓쳤고, kqueue 감시기는 이름 바꿈을 늦게 전달했다.

core는 감시기를 Go 패키지 하나와 Rust crate 하나의 쌍으로 제공하고, [host](../spec/hosts.ko.md)의 규칙 아래 한 벌의 계약 케이스로 맞춘다. Go host와 sidecar-files는 Go 패키지를, Rust host와 sidecar-vt는 Rust crate를 쓴다. 각 프로세스가 시스템 감시를 직접 쓰므로, 어떤 프로세스도 다른 프로세스가 깨워 주기를 기다리지 않는다. 어느 부분도 C를 쓰지 않는다.

백엔드는 계약 케이스가 고르며, 이미 있다는 이유로 자리를 얻는 것은 없다.

- 플랫폼마다 후보 하나하나가 같은 계약 케이스를 macOS와 Linux에서 실제 파일 연산으로 돌리고, 케이스마다 결과를 기록한다. 후보는 fsnotify나 지금의 `notify` 같은 라이브러리, Go host가 쓰는 포크, 우리 코드다.
- 라이브러리는 통과한 것에 쓰고, 우리 코드는 어떤 후보도 통과하지 못한 케이스만 맡으며, 그 코드마다 라이브러리가 실패한 케이스를 밝힌다.
- 지금 있는 코드도 다른 후보와 같다. Go host의 fsnotify 포크, Rust host의 kqueue 감시기, sidecar-files의 kqueue·inotify 코드, sidecar-vt의 `notify` 8.2는 케이스에 실패하는 곳에서 바꾼다. 포크는 케이스가 보여 주는 upstream 결함이 있을 때만 남는다.
- host 정책 파일 감시에 기록된 측정([host](../spec/hosts.ko.md)의 H10)은 지금 버전에서 계약 케이스로 다시 돌린다. 측정하지 않은 버전에 대해서는 아무것도 정하지 않기 때문이다.
- 어떤 코드도 한 백엔드의 의미에 기대지 않는다. 케이스가 계약이 약속하는 이벤트를 밝히고, 각 백엔드는 그것을 충족하거나 선택되지 않는다.

- 감시는 절대 경로를 하위 폴더 포함 여부와 함께 받고, 시스템이 모든 경로를 잡은 뒤에 답한다. 그래서 읽는 쪽은 답 뒤에 한 번 읽으면 그 뒤의 변경을 놓치지 않는다.
- 같은 경로와 하위 폴더 포함 여부는 같은 감시를 돌려주고, 경로마다 시스템 감시 하나를 참조 수로 공유한다.
- 이벤트는 무언가 바뀌었다는 사실과 감시만 알린다. 무엇이 바뀌었는지는 읽는 쪽이 읽어서 정한다.
- 없는 경로는 가장 가까운 상위 폴더로 감시하다가 생기면 넘겨받는다. 지웠다 다시 만든 파일은 다시 감시한다.
- 폴링 백엔드는 없다. macOS의 하위 폴더 감시 백엔드는 측정으로 정한다. 계약 케이스는 macOS와 Linux에서 파일 연산을 직접 해서 돌린다.

`runtime.files.watch`(F1871)는 그 위의 플러그인 계약이다. 답 `{watch}`는 시스템이 경로를 잡은 뒤에 오고(`stop.ready`), `files.changed {watch}`는 무효화만 알리며, 감시는 `unwatch`, surface 닫힘, 뷰 문서의 끝, 창 닫힘으로 끝난다.

## 대체하는 워크벤치가 가져갈 것

지금 워크벤치를 대체하는 워크벤치는 다음 계약을 가져가고 그 공유 케이스를 돌린다.

1. 탭 오버레이(F1844, F1851–F1855): 오버레이 surface 종류 `overlay/<tab>/<plugin>.<id>`, 카드 머리의 토글, 오버레이 상태
2. 뷰 import map 항목 `@soksak/plugin-api/ui`(F1865)와 뷰에 모든 테마 토큰(F1867)
3. surface 표시 방식과 모달 대기열(F1868), `core.url.open`
4. 숨은 탭의 프로그램 상태와 `core.tab.read`(F1869), 프로그램 상태 규칙 하나(F1876 이후)
5. 빈 카드 본문과 `core.card.empty-add`(F1872)
6. owned session 화면 이벤트(F1873)
7. 파일 감시 라이브러리 위의 `runtime.files.watch`(F1871), Linux는 inotify

## 인수 조건

각 항목은 고치기 전에 실패하는 Red 테스트와 고친 뒤 통과하는 Green 실행을 갖추고, 그 저장소의 검사를 통과하고, 일회용 앱 인스턴스에서 동작마다 전후 캡처를 남겨 증명한다. 테스트로만 증명한 부분은 그 항목에 그렇게 적는다.
