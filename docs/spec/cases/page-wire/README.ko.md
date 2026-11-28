# Page-wire cases

[English](README.md)

page-wire case는 workbench page와 host 사이의 교환 한 번을 기록한다. page가 `@soksak/runtime`의 `host` transport로 보내는 각 호출(`host.call(name, payload, options)`), host가 그 호출에 주는 응답, 그리고 page가 `host.on(event, listener)`로 등록한 listener에 host가 보내는 각 notice가 기록된다. workbench page는 [host.js](../../../../packages/workbench/host.js)와 [log-policy.js](../../../../packages/workbench/log-policy.js)에서 이 transport를 읽고, 애플리케이션 runtime이 이를 구현한다(예: [apps/wailsv3/runtime/index.js](../../../../apps/wailsv3/runtime/index.js)의 `host.call`).

case는 이 디렉터리의 추적되는 JSON 파일 하나다. consumer는 workbench page다. page의 테스트는 case의 응답으로 page의 호출에 답한다. producer는 host 패키지다. 같은 case를 실제 host에 실행하고 각 응답이 case가 기록한 것과 같은지 확인한다. [테스트 종류](../../../operations/examples.md#test-kinds) 규칙은 wire consumer에 이를 요구한다.

## 파일

- 파일 이름은 `<name>.json`이며, `name` 멤버는 `.json`을 뺀 파일 이름과 같다.
- 시험 하나가 case 하나를 고른다. 두 시험 범위가 고른 case 이름은 `make check-page-wire-cases`가 실패시킨다. 시험 범위는 `test(` 호출이며, 모듈 범위는 모든 시험 밖의 파일이다. 각 범위는 자기 이름을 고르고, 범위의 파일 이름이 그 이름을 유일하게 한다.
- 파일 이름 접두사는 호출의 영역(`log-`, `overlay-`, `workspace-`)이거나 case 를 재생하는 시험 파일 이름에서 `.test.mjs` 를 뺀 것이다(예: `exposure.test.mjs` 의 trace 시험은 `exposure-trace-`).

## 멤버

| 멤버 | 필수 | 의미 |
| --- | --- | --- |
| `name` | 예 | case 이름이며 파일 이름과 같다. |
| `description` | 예 | 호출이 하는 일과 응답이 무엇인지 설명하는 한 문장(영어). |
| `replay` | 예 | `true`이면 producer가 실제 host에서 case를 실행한다. `false`이면 `reason`이 필요하다. |
| `reason` | `replay`가 `false`일 때 | producer가 case를 실행하지 않는 이유. |
| `window` | 아니오 | case가 window를 필요로 하면 `true`다. 그 호출들이 window 또는 application의 상태를 읽는다(예: `sidecarsRetain`, `appearance`). window가 없는 producer는 `window: true`인 case를 건너뛰고 이유로 `window`를 적는다. window가 있는 producer는 `replay: true`인 모든 case를 window case를 포함해 실행한다. |
| `filter` | 아니오 | reader가 step과 맞추지 않고 `calls`에도 세지 않은 채 응답하는 call 이름의 목록. 이름은 `notificationState`(`{"authorization": "notDetermined", "error": null}`로 응답), `setTheme`(`null`로 응답), `setMenuLanguage`(`null`로 응답)이다. reader는 다른 이름을 거부한다. |
| `variables` | 아니요 | host나 page가 고르는 값. 각 변수는 `"<name>": {"type": ..., "example": ..., "source": ...}`이다. |
| `writer` | 아니요 | case가 실행되는 host의 event writer 상태. `policy`가 `true`이면 writer에 policy 파일(설정 디렉터리의 `log-policy.json`)이 있다. 멤버가 없으면 writer에 policy 파일이 없다. |
| `projects` | 아니요 | producer가 step 전에 registry에 등록하는 project를 배열 순서대로 말한다. 각 project는 `{"id": ..., "root": "$<name>", "files": {...}}`이다. `id`는 project 식별자이다. `root`는 producer가 고르는 값을 담는 `string` 타입 변수이며, producer가 그 값의 폴더를 만든다. `files`는 root를 벗어나지 않는 root 기준 상대 경로에서 JSON 객체를 파일로 쓴다. producer는 실제 root와 identity로 workspace `add` 요청을 통해 각 project를 등록한다. root를 포함한 응답 텍스트는 `string` 변수이며 타입으로만 검사한다. 멤버가 없으면 registry는 비어 있다. |
| `workspace` | 아니요 | 시작할 때 page가 읽는 workspace의 저장 문서이다. window 실행이 시작 전에 설정 디렉터리에 쓴다. 세 멤버를 가진 객체이며, 각 멤버는 그 파일의 저장 형식이다. `settings`는 settings.json(`{"format": 1, ...}`, `format`을 뺀 공통 설정이 키)이고, `projects`는 projects.json(`{"format": 4, "projects": [...]}`)이며 각 project의 `root`는 producer가 만든 폴더를 담는 `string` 변수 `$<name>`이다(`projects` 멤버와 같은 규칙), `plugin-data`는 plugin-data.json(`{"format": 1, "plugins": {...}}`)이다. 멤버가 없으면 그 파일은 없다. reader는 다른 멤버, 파일의 `format`과 다른 저장 형식, 같은 registry를 말하는 `workspace.projects`와 `projects`를 함께 가진 케이스를 거부한다. 기록의 seed도 이 같은 문서를 주므로 케이스와 seed의 형태는 하나이다. |
| `steps` | 예 | 순서가 있는 교환. 빈 배열이면 page가 호출을 보내지 않는다. |
| `start` | 아니오 | 이 디렉터리의 시작 케이스 이름. 그 step들이 이 케이스의 step 앞에 재생되며, 그 variables와 `filter`도 이 케이스에 적용된다. 시작 케이스는 `start` 멤버가 없다. 연결된 설정 탭 테스트는 `settings-start-dark`, `settings-start-light`, `settings-start-stored-common` 중 하나를 시작으로 하는 실행 케이스를 이름으로 가리킨다. |
| `commands` | 아니오 | window case의 page 동작 목록이며, 각 항목은 `{"before": <인덱스>, "name": <선언된 command>, "params": <객체>}`다. producer는 case의 인덱스 `before` step 앞에서 그 command를 `command <json>`으로 실행한다(시작 케이스의 step은 세지 않는다, `Producer 실행` 절). `window: true`가 아닌 case는 `commands` 멤버가 없다. |

변수 이름은 소문자, 숫자, 하이픈으로 된 형식이다. `type`은 `string`, `number`, `integer`, `boolean`, `object`, `array`, `null` 중 하나이거나 그 목록이고, `example`은 그 type의 값이다. `source`는 `host`(기본값) 또는 `page`다.

- host 변수는 응답이나 notice에서 host가 고르는 값을 뜻한다. 그 자리의 문자열 `$<name>`이 그 값이다. reader는 `example` 값으로 치환하고, producer는 선언된 `type`의 모든 값을 받아들인다. 기록은 응답 값이 case의 host 변수 `example`과 같으면 그 변수로 쓰므로, 응답에 host 값의 리터럴이 남지 않는다.
- page 변수는 호출에서 page가 고르고 실행마다 반복할 수 없는 값을 뜻한다. 예를 들면 `performance.now()`의 시각이나 생성된 식별자다. reader는 그 자리에서 선언된 `type`의 모든 값을 받아들인다. 첫 값이 변수를 묶고, 이후 호출에서 쓰면 그 값과 같아야 하며, 이후 응답이나 notice에서 쓰면 그 값이 된다. producer는 호출에 `example` 값을 보낸다.
- 호출에는 host 변수가 없다.

## Step

step은 여섯 객체 중 하나다.

- `{"call": {"name": ..., "payload": ..., "cids": [...]}}`: page가 host 메서드 `name`을 호출한다. `payload`는 호출의 인자 하나이며, page가 인자를 보내지 않으면 없다. `cids`는 page가 호출과 함께 넘기는 상관 식별자 목록이며, 넘기지 않으면 없다.
- `{"reply": {"result": ...}}` 또는 `{"reply": {"error": "..."}}`: 바로 앞 호출에 대한 host의 응답이다. `result`는 호출이 resolve하는 JSON 값이며, host가 아무것도 답하지 않으면 `null`이다. `error`는 호출이 reject하는 오류 텍스트다. host는 실패한 호출에 텍스트로 답하고, 각 애플리케이션의 runtime은 그 텍스트를 가진 `Error`로 reject하므로(Wails runtime의 `RuntimeError`, Tauri runtime은 command 값을 감싸는 `hostInvoke`의 `Error`) page는 `Error`가 아닌 reject를 받지 않으며, code와 data를 가진 구조화된 오류 객체는 wire의 값이 아니다. `"held": true`이면 reader가 테스트가 풀 때까지 응답을 붙잡으므로, 테스트는 호출이 끝나지 않은 동안 page가 동작하게 할 수 있다. producer는 이 응답을 다른 응답처럼 비교한다. 오류 텍스트는 텍스트의 일부를 변수로 가질 수 있다(`$temp-dir/plugins/registry.json does not exist`). 각 변수는 호출 오류의 문자열 한 조각을 나타내며 나머지 텍스트는 같아야 한다. 변수만으로 된 텍스트는 어떤 텍스트와도 맞으므로 거부한다.
- `{"notice": {"event": ..., "payload": ...}}`: host가 page가 `event`에 등록한 listener에 인자 하나 `payload`와 함께 notice `event`를 보낸다. notice에 인자가 없으면 `payload`는 없다.
- `{"listen": {"event": ...}}` 또는 `{"listen": {"event": ..., "error": "...", "held": true}}`: page가 `host.on(event, listener)`로 `event`의 listener를 등록한다. `error`가 없으면 등록은 unsubscribe 함수로 resolve한다. `error`가 있으면 등록은 그 텍스트로 reject하고 listener는 등록되지 않는다. `"held": true`이면 reader가 응답과 마찬가지로 테스트가 풀 때까지 등록의 settle을 붙잡는다. `"unsubscribeError": "..."`는 resolve한 등록의 unsubscribe 함수가 listener를 제거한 뒤 그 텍스트의 오류를 throw하게 한다. `error`가 있는 등록에는 unsubscribe 함수가 없다.

- `{"change": {"state": ..., "value": ...}}`: 다음 step 전에 window의 상태 하나가 바뀌고, 그 변화가 일으키는 각 구독이 그 이벤트를 다음 step의 시점에 push한다. `state`는 `settings`(`value`는 plugin 설정의 객체), `textSize`(`value`는 글자 크기 배율), `logLevels`(`value`는 각 class의 저장된 수준 객체), `run`(run이 시작하면 `true`, 끝나면 `false`인 `value`), `leftOut`(view의 section이 그림에서 빠지면 `true`, 다시 그려지면 `false`인 `value`), `data`(`key`와 함께, 시작 project의 project data `key`가 `value`가 되며, `plugin`을 함께 두면 plugin의 의존 `plugin`의 project data `key`가 `value`가 된다), `status`(`name`과 함께, status `name`이 `value`가 되며, 그 status가 surface에서 watch되면 `surface`를 함께 둔다), `frame`(`view`와 함께, view의 surface `view`에 적용된 frame이 `value`가 되며, 없으면 `null`이다) 중 하나다. change는 호출이 아니며 응답이 없다. page는 change에 호출을 보내지 않으므로 호출 매칭은 change를 보지 않고, 테스트가 case가 그 step에 이르면 change를 실행한다.
- `{"close": {}}`: view가 닫힌다. page는 view의 각 구독을 끝내므로, 이 step 뒤의 각 change는 아무것도 push하지 않는다. step은 member가 없고 page는 이 step에 호출을 보내지 않는다. 테스트는 구독을 닫기 전, view를 닫는 자리에서 reader의 `close()`로 이 step을 실행한다. view를 닫은 결과로 page가 보내는 호출(예: unwatch의 forward)은 case의 뒤따르는 step이다.

호출 step 다음에는 그 호출의 응답 step이 오고, notice와 listen step은 그 쌍 사이에 온다. 호출은 page의 호출과 필드 단위로 정확히 비교하며, JSON 인코딩 후에 비교한다. 따라서 없는 필드와 `null`은 서로 다른 값이다.

## Reader 동작

workbench 테스트 runtime(`packages/workbench/test/runtime/page-wire.js`이며, `packages/workbench/test/runtime/index.js`의 `selectPageWire`가 선택한다)은 page의 호출에 step 순서대로 답한다. case 형식의 검사와 호출 매칭, 변수, 붙잡힌 항목, case의 끝은 `@soksak/plugin-api/wire-case`이며, view-wire reader(`@soksak/plugin-api/testing`의 `openView`)와 공유한다.

- 자기 stream의 다음 호출이 아닌 호출은 reject되며, 차이가 failure로 남는다. host 메서드 `log`의 action `batch` flush 호출이 한 stream이며 그 안의 순서로 맞춘다. flush는 batcher의 timer가 울릴 때 나가므로 다른 호출 사이에 놓이는 자리는 정해지지 않는다. `policy`를 포함한 그 밖의 호출, notice, listen step은 case의 순서를 따른다. action `clock`의 `log` 요청은 test가 아니라 page 프로세스에 속한다. page는 프로세스당 한 번 보내므로 어떤 case도 그 요청을 가지지 않는다. reader는 기록에서는 실행의 읽기값으로, 재생에서는 고정된 읽기값으로 응답하며 step을 소비하지 않는다. 기록은 그 요청에 step을 쓰지 않으므로, case의 내용이 프로세스에서 어느 test가 먼저 clock을 보냈는지에 따라 달라지지 않는다. page는 그 요청을 프로세스의 첫 batch에 이벤트 `workbench.log.clock`으로도 보고하며, reader는 보내거나 기록하는 모든 batch에서 그 이벤트를 뺀다.
- 자기 stream의 마지막 step 뒤의 호출은 reject되며, failure로 남는다.
- reader의 `calls` 목록은 page의 모든 호출을 담으므로, 테스트가 기대하는 호출과 비교할 수 있다.
- listen step이 없는 case는 page의 등록을 기록하지 않는다. 각 `host.on`은 listener를 등록하고 즉시 resolve한다. listen step이 하나 이상 있는 case는 page의 모든 등록을 기록하므로, 각 `host.on`은 다음 step이 답한다. 그 step은 해당 event의 listen step이어야 한다. 다음 step이 아닌 등록은 reject되며, 호출과 마찬가지로 차이가 failure로 남는다. 마지막 step 뒤의 등록도 failure다. 기록은 이런 case의 수락된 등록마다 listen step을 쓰며, 거부된 등록은 기록하지 않는다. 등록은 page에 속하므로 producer는 listen step이 있는 case를 실행하지 않는다.
- `release(key)`는 붙잡힌 응답 또는 등록을 settle한다. `key`가 없으면 가장 오래된 것을 settle한다. 숫자 `key`는 그것을 붙잡은 case step의 index(응답은 call step, 등록은 listen step)이고, 문자열 `key`는 호출 또는 이벤트의 이름이며 그 이름의 가장 오래된 붙잡힌 항목을 settle하므로, 테스트는 붙잡힌 항목을 순서와 상관없이 settle할 수 있다. 붙잡힌 항목이 없는 `key`는 실패이며 `release`가 throw하고 `finish()`가 보고한다.
- `unsubscribed`는 page가 등록이 resolve한 함수로 제거한 listener의 event를 제거한 순서대로 담는다.
- 환경 변수 `PAGE_WIRE_TRACE=1`이면 reader가 page가 보내는 각 호출을 맞든 틀리든 표준 오류에 쓴다. case를 쓰는 사람은 이것으로 page의 호출 순서를 읽는다.
- `deliverNotice()`는 다음 step을 실행한다. 그 step은 notice여야 하며, page가 그 event에 등록한 각 listener를 호출한다. listener가 없는 notice는 failure다. 테스트는 host가 notice를 보낼 시점에 이를 전달한다. 기록 중에는 테스트가 event와 payload를 준다. `deliverNotice({event, payload})`는 생성된 식별자를 page 변수로 이름 붙인 notice step을 쓰며, 이것이 없는 `deliverNotice()`는 기록이 거부한다. 재생은 준 notice를 notice step과 비교하며, 차이는 failure다. `PAGE_WIRE_NOTICE_LOG=<file>`는 테스트 소스의 진단이다. 인자 없는 `deliverNotice()`마다 호출 위치와 replay가 실행하는 notice의 event, payload를 담은 JSON 줄을 그 파일에 덧붙인다.
- `change(change)`는 테스트가 만드는 change를 받는다. 재생은 다음 step을 실행한다. 그 step은 주어진 change와 같은 change여야 하며, 테스트가 window의 상태를 page가 읽는 source에 적용하도록 그 객체를 반환한다. 기록은 주어진 change를 step으로 쓰고 그것을 반환한다. case에 change step이 있는 자리에서 page가 호출하면, 다른 step과 같이 failure다.
- `close()`는 다음 step을 실행한다. 그 step은 close step이어야 한다. 기록은 테스트가 view를 닫는 자리에 close step을 쓴다. case에 close step이 있는 자리에서 page가 호출하면, 다른 step과 같이 failure다.
- `finish()`는 async다. 먼저 page의 로그 flush를 기다려서 page가 끝에 보내는 batch가 대조되게 하고, 그다음 남은 failure가 있거나, 실행되지 않은 step(어느 stream이든)이 있거나, 풀리지 않은 응답이 있으면 throw한다. 테스트는 본문 끝에서 이를 await하며, await하지 않은 호출은 workbench 테스트가 거부한다.
- 기록(`PAGE_WIRE_RECORD=<case 이름>`)은 page가 실행마다 만드는 식별자, 즉 operation 식별자 `p<uuid>.<sequence>`나 document의 식별자 `<uuid>`를 page 변수 `generated-<n>`(예시 값 포함)으로 적어, case가 한 실행의 값을 담지 않게 한다. 기록은 시작 case가 재생하는 step을 쓰지 않으며, 그 `finish()`는 자기가 남긴 failure만 검사한다. 기록은 `finish()`가 throw하면 case도 그것이 이름 짓는 시작 case도 쓰지 않으며, 각 파일은 임시 파일에 쓴 뒤 이름을 바꿔 덮어쓰므로 읽는 쪽이 case의 일부만 보지 않는다.
- page를 시작하는 케이스는 `start` 멤버로 시작 케이스를 이름 짓고, 그 시작 step을 자체로 가지지 않는다. reader는 처음 step들이 시작 케이스의 step들을 복사한 케이스를 거부하며, 기록도 같은 복사를 거부한다. 그래서 시작의 변경은 케이스 자신의 시작 케이스를 거쳐 적용된다. 기록은 기록한 케이스마다 시작 케이스 하나를 쓴다. 이름은 `start-<hash>`이고, hash는 케이스 이름, step, step이 쓰는 변수의 canonical JSON에 대한 SHA-256의 앞 8자리 16진수이므로, 시작 내용이 같은 두 케이스는 시작 케이스를 공유하지 않는다. 테스트는 `startPageStores`가 반환한 직후 `markStart()`로 page 시작의 끝을 표시한다(`test/runtime/index.js`의 `startPage`). `start` 멤버가 있는 케이스의 재생은 표시 전에 재생한 step 수가 시작 케이스의 길이와 다르면 실패하고, `start` 멤버가 없는 케이스의 재생은 표시 지점에서 실패한다. 기록은 `start` 멤버를 쓴다. 표시 전에 기록한 step들이 같은 step을 가진 시작 케이스를 이름으로 가리키고, 없으면 `start-<hash>` 케이스가 그 step들을 가진다. `<hash>`는 step들과 그것이 쓰는 variables를 키를 정렬한 canonical JSON으로 적은 SHA-256의 앞 8자리 hex다. 같은 시작은 한 파일을 공유하며, 이름은 폴더의 다른 파일에 의존하지 않는다. 표시 뒤의 step들은 그 멤버 아래에 쓰인다. 기록된 호출 없이 끝난 표시는 시작 케이스와 `start` 멤버를 쓰지 않는다.
- 기록은 생성 식별자를 page 변수로 이름 붙일 때, 케이스가 같은 호출(또는 notice)의 같은 경로에 같은 값의 리터럴을 가지지 않은 곳에만 붙인다. 그 경로의 리터럴은 고정 데이터이므로 기록은 그대로 두고 변수를 만들지 않는다. 경로는 호출 안에서 값의 키 경로(`payload.id`, `payload.cids` 등)다. 기록은 case 응답의 page 변수를, 맞는 case 호출에서 page가 그 변수에 보낸 값으로 답하므로 응답에 page의 식별자가 담긴다. 기록된 호출과 그 응답은 같은 응답 키의 case 호출과 응답의 변수를 case의 순서대로 유지하므로, page가 case와 다른 순서로 보내는 호출도 자기 변수를 유지한다.
- 기록(`PAGE_WIRE_RECORD=<case 이름>`)은 그 이름의 case만 쓴다. 실행의 다른 case는 자기 steps로 재생하므로, 여러 case를 여는 test 파일도 그중 하나를 기록할 수 있다. 기록은 쓰고 있는 case가 가진 reply로 답하지 않는다. 호출은 테스트가 그 reply key에 선언한 reply(`declareRecordedReply` 또는 `wire.declareReply`)로 먼저 답하고, 그다음 `shape.recordReplies`가 답한다. `shape.recordReplies`는 page의 고정 reply와 기록의 host 상태(시드된 workspace와 기록이 적용한 쓰기)를 가진다. 어느 쪽도 없는 호출은 거부된다. 기록은 case의 `replay` 값과 `reason`을 그대로 둔다. 구분자는 payload의 `action`이고, action이 없으면 payload의 `kind`이므로, `workspace`의 설정 쓰기는 snapshot의 reply가 아니라 같은 kind의 held reply를 받는다. 일괄 기록은 `PAGE_WIRE_RECORD=*`로 파일이 여는 모든 case를 쓰고, `PAGE_WIRE_RECORD_LIST=<경로>`(저장소 밖의 파일)에 열린 case마다 `open <case>`, 쓴 case 파일마다 `write <case>` 줄을 받으므로, 일괄 기록기는 각 case를 열고 쓰는 파일에 귀속시킨다.
- 기록은 `appearance`와 `workspace`의 `tabState`, `tabStatePut`을 case의 reply 없이 답한다. `appearance`의 reply는 host 변수 `appearance`(host가 보고하는 `mode`를 가진 객체)이므로, 기록된 case는 그것을 `$appearance`로 이름 짓고 변수를 선언한다. `tabStatePut`은 쓴 파일의 크기인 host 변수 `tab-bytes`로 답한다. `tabState`는 이 기록의 첫 put 전에는 `null`을 주고, 그 뒤에는 이 기록의 put들이 만든 문서 `{format, tabs}`를 준다. 각 put은 항목 하나를 정하고, `null` 항목은 그것을 지운다.
- 기록은 `holdNext(key)`(`key`는 호출 이름, 또는 `workspace:snapshot`처럼 식별자를 붙인 이름)로 테스트가 선언한 reply만 보류한다. 선언된 reply는 재생과 같이 case에 보류로 기록되므로 page는 release를 기다린다. case가 이미 가진 reply의 held 표시는 물려받지 않는다. 재기록은 현재 테스트가 선언한 보류를 쓰기 때문이다.
- 기록은 case가 끝날 때 step을 쓴다. 기록된 호출이 하나도 없는 기록은 case도 시작 case도 쓰지 않으므로 커밋된 case가 test가 그 호출을 다시 보낼 때까지 step을 유지하며, 일괄 실행 목록은 그 case를 `skip`으로 적는다. 끝내지 못하고 실패한 test가 연 case는 test 뒤에 runtime이 닫으므로, 다음 기록이 거부되지 않는다. test 밖에서 file이 연 case는 그 case를 끝내는 test가 끝낼 때까지 열려 있다. case 파일은 기록의 표준 형식으로 쓴다: 들여쓰기 두 칸의 JSON, 멤버마다 한 줄, 끝의 줄바꿈이다.
- case는 같은 파일의 앞선 test들이 남긴 상태에서 page를 기록한다. 파일의 test들은 한 process에서 순서대로 실행되므로, 앞선 test가 남긴 page 로그, 모듈 상태, flush한 batch가 case가 기록하는 상태의 일부다. replay도 같은 순서로 test를 실행하므로 case를 그 상태에서 검사한다.
- page 변수 이름이 `generated-<n>`이면 재생에서 식별자의 첫 값에 묶이며, 그 뒤의 모든 호출에서 같은 값이어야 한다. 기록은 page가 실행마다 만드는 식별자를 예시 값과 함께 그런 변수로 적는다. 식별자는 operation이면 `p<uuid>.<sequence>`, document이면 `<uuid>`다.
- 측정 필드는 실행이 만드는 값을 담는 필드다. page가 기간으로 재는 값(`micros`, `us`)이나 실행이 쓰는 시각(`lastOpened`, `workspace` patch가 쓰는 마지막 열림 시각, `started_at`, 실행의 시작 시각), 또는 log 이벤트의 시계 읽기값(`ts_us`, `mono_ns`)이다. page는 이 값을 실행의 시계에서 가져온다. 필드는 reader의 `measuredFields`가 나열한다. case는 그 필드에 표식 `<measured>`를 담으며, reader는 그 자리에 음이 아닌 유한한 수를 모두 받아들이므로 case가 한 실행의 값을 담지 않는다. 기록은 측정된 수 자리에 표식을 적는다.
- log의 clock 응답(`action`이 `clock`인 `log`, 읽기값 `ts_us`와 `mono_ns`)은 측정 필드다. 기록은 실행의 실제 읽기값으로 응답하고 그 요청에 step을 쓰지 않는다. 재생은 측정된 clock 읽기값에 고정된 읽기값 하나로 응답한다. `ts_us`는 1767225600000000, `mono_ns`는 1000000000이다(2026-01-01T00:00:00Z와 1초). 그래서 case를 재생할 때마다 page가 같은 시각을 본다.
- 게이트된 log의 개수(`workbench.log.gated`의 `count`)는 측정 필드다. 창이 실행에서 그리는 frame이 그 수를 정하기 때문이다. reader는 그런 필드를 event별로 `measuredEventFields`에 나열하고, case는 그 값을 `<measured>`로 적는다.
- case가 작성한 held 응답(`"held": true`)은 case가 단언하는 내용의 일부이므로, 기록은 case의 작성된 held step을 그대로 두고 나머지 step만 기록한다.
- 기록된 `setTheme` payload의 theme token은 page가 고른 theme의 token과 같아야 한다. 고른 theme은 마지막으로 기록된 설정 값의 theme이며, `workspace` 설정 쓰기의 `patch.theme` 또는 snapshot 응답의 `result.theme`이다. 그런 값이 기록되지 않았으면 선언된 기본값(`settings.defaults.theme`)이 고른 theme이다. theme의 scheme은 token을 고르는 데 쓰지 않는다.
- `setTheme` 호출의 payload는 page가 선언된 theme과 설정으로 고르므로, case는 그것을 `object` 형식의 page 변수 `theme-<n>`(호출 순서대로 번호)으로 담는다. reader는 case 파일 이름을 밝히며 literal payload를 거부한다. 기록은 각 payload를 예시 값과 함께 그런 변수로 쓰므로, 선언에 token이 추가되어도 case는 바뀌지 않는다.

## Producer 실행

page-wire producer를 가진 각 패키지는 `replay: true`인 case를 실제 host에 실행한다. Go producer는 window 없이 host를 실행하고 notice는 window의 listener에만 전달되므로, notice나 listen step이 있는 `replay: true` case를 거부한다. 그런 case는 window가 있는 producer가 실행할 때까지 `replay: false`와 그 이유를 가진다. 실제 host가 case와 다르게 응답하면 host 또는 case의 결함이다. change step이나 close step이 있는 case는 상태와 view의 종료가 window에 속하므로 `replay: false`다. window가 필요한 case는 `window: true`와 `replay: true`를 선언한다. producer는 case의 step 순서대로 실행하며 두 stream을 구분하지 않는다: `log` 호출의 응답은 event writer의 상태에만, `workspace` 호출의 응답은 저장소에만 달려 있으므로, 두 stream 사이의 순서는 producer가 비교하는 어떤 응답도 바꾸지 않는다. host의 producer runner는 `packages/host/go/tests/page_wire_test.go`(`TestPageWire`)다. 이 runner는 `replay: true`인 각 case를 bindings의 기록 진입점(`host.RecordedCall`)과 각 호출의 host 메서드가 실행하는 작업(`log`는 `host.LogCommand`, `workspace`는 `host.Workspace.Apply`)을 거쳐 실행한다. 이 디렉터리 case의 응답은 요청에 대해 host 소스가 돌려주는 값이다: `packages/host/go/src/event_relay.go`의 `log` 호출(`LogCommand`, `Log`), `packages/host/go/src/log_policy.go`의 `setLogPolicy`, `packages/host/go/src/workspace.go`의 `workspace` 호출(`snapshot`, `Apply`, `runWorkspace`). Rust producer runner는 `packages/host/rust/tests/page_wire_test.rs`이며, 비교와 예시 값을 view-wire runner와 공유하고(`packages/host/rust/tests/support/wire_replay.rs`), 같은 규칙으로 case를 읽고 `log`는 `event_relay::log_command`로, `workspace`는 `Workspace::apply`로 실행한다. 그 답은 `packages/host/rust/src/event_relay.rs`와 `packages/host/rust/src/workspace.rs`의 값이다.

wailsv3 host의 windowed producer는 `window: true`인 case를 test binary의 자식 프로세스에서 실행하며, 이 자식 프로세스는 workbench page가 있는 host의 window를 연다. 자식은 page의 각 호출을 표준 출력에 `call <json>` 줄로 쓰며, 그 객체는 `name`, `payload`, `cids`와 host가 준 응답(`result` 또는 `error`)을 가진다. 테스트 프로세스는 case의 notice를 그 앞의 호출 step이 모두 실행된 뒤 `notice <event>` 줄로 자식의 표준 입력에 쓰고, 테스트 프로세스는 `commands` 항목을 그 인덱스 앞의 호출 step이 모두 실행된 뒤 `command <json>` 줄로 쓴다. 그 객체는 `name`과 `params`를 가진다. 자식은 그 command를 외부 command 요청이 가는 경로인 host relay를 거쳐 exposure 요청 `command.run`으로 page에 보내며, page는 호출 `exposureReply`로 답하고, case는 이것을 step으로 기록한다. 자식의 page 호출 진입점은 `packages/host/wailsv3/src/bindings.go`의 `Bindings.Call`이며, 이 진입점은 각 호출의 이름을 page의 메서드 이름으로 쓴다. window에서는 순서와 완전성의 규칙이 다르다. 순서는 node replay가 소유한다. node replay의 응답은 즉시 오므로 그 순서가 결정적이다. window에서는 서로 독립인 시작 호출의 순서가 host의 응답 지연에 따라 달라지므로, 순서를 엄격히 맞추면 시간을 재는 것이 된다. window producer는 host의 응답과 호출 집합의 완전성을 소유한다. 각 호출 줄은 이름과 payload가 같은 첫 번째 미실행 step과 맞추므로, 같은 호출끼리는 case의 순서대로 맞고, 그 step의 응답은 node replay와 같이 비교한다. 어떤 미실행 step과도 맞지 않는 호출 줄은 즉시 실패하고, case가 끝났을 때 아직 실행되지 않은 step이 있으면 case가 실패한다. `log`의 flush 호출(`clock`과 `batch`)은 맞추지 않는다. batcher의 타이머가 page가 보내는 개수와 시각을 정하기 때문이다. `listen` step도 맞추지 않는다. `host.on`은 page의 native listener에 등록하며 host 호출을 만들지 않으므로 window가 등록을 볼 수 없고, window는 그 step을 건너뛴다. 각 줄은 처음 다른 곳에서 실패한다. 자식은 표준 입력이 끝나면 끝나며, 자식이 오류로 종료하면 테스트 프로세스는 실패한다. runner는 각 notice step을 그 index 앞의 call step이 모두 재생된 때 `notice <json>` 줄로 쓰며, 자식은 notice를 page window의 event로 보내고 step에 payload가 있으면 그것을 유일한 인자로 준다. notice에는 ack가 없다. page가 notice를 받았다는 사실은 page의 이후 호출이 보여준다.

## 한계

- case는 host가 읽는 상태를 말하며, 그 상태를 만드는 방법은 말하지 않는다. registry의 project는 `projects` 멤버로 만들며, 다른 registry 상태는 형식이 아직 이름으로 정하지 않는다.
