# Activity

[English](activity.md)

tab의 activity는 사람이 tab을 열지 않고도 그 surface가 무언가를 실행하는지, 사람을 기다리는지, 실패로 끝났는지 알게 한다. plugin은 surface의 activity를 status로 보고하고, 각 창은 모든 card, group card, space의 activity를 그 tab들의 activity에서 얻고, application은 모든 project의 activity를 그 space들의 activity에서 얻으며, core는 그것을 status로 보고하고 각 workbench에서 icon으로 그린다. core는 plugin을 이름으로 알지 않는다.

## Activity의 종류

activity는 높은 것부터 낮은 것 순서로 다음과 같다. `running`은 `failed`보다 높다. 지금 일을 실행하는 holder는 이미 끝난 실패보다 그 일을 먼저 보이기 때문이다:

| Activity | 뜻 |
| --- | --- |
| `attention` | surface가 사람을 기다린다. 예를 들어 program이 승인이나 답을 묻는다 |
| `running` | surface가 program이나 agent 같은 무언가를 실행한다 |
| `failed` | surface가 실행한 것이 실패로 끝났다 |
| `idle` | surface가 일하지 않고 대기 중인 승인이나 답이 없다. 예를 들어 prompt의 shell이나 자기 prompt에서 쉬는 program이다 |

## 선언

plugin의 status 항목은 surface의 activity를 보고하는 status를 멤버 `activity: true`로 표시한다([항목 필드](exposure.ko.md#항목-필드)). 그런 status의 값은 activity 자체로, string `attention`, `failed`, `running`, `idle` 중 하나이거나 activity가 없음을 뜻하는 `null`이다. terminal의 상태처럼 상태가 object인 plugin은 이 string을 별도 status로 내보내므로, 자기 상태 중 어느 것이 실패인지는 core가 아니라 plugin이 정한다. 각 reader의 manifest 검사는 다른 형식을 다음 문구로 거부한다. `<at>`은 `<plugin> exposes <status>`다:

| 찾은 것 | 문구 |
| --- | --- |
| `true`가 아닌 `activity` | `<at>: activity must be true` |

`docs/spec/cases/manifest-validation.json`의 case가 `packages/plugin-api`, `packages/sok/go`, `packages/sok/rust`의 reader에 대해 이 문구를 담는다.

### Note

status 항목은 그 대신 멤버 `note: true`로 surface의 note를 주는 status를 표시할 수 있다. note는 plugin이 activity 옆에 보이는 짧은 글로, 보고의 단계 `2/4`나 역할 `리더` 같은 것이다. 그런 status의 값은 1자에서 16자의 text이거나 note가 없음을 뜻하는 `null`이다. note status를 선언하지 않은 plugin은 note를 보이지 않는다. 각 reader의 manifest check는 다른 형태를 다음 문구로 거절하며, `<at>`은 `<plugin> exposes <status>`다.

| 찾은 것 | 문구 |
| --- | --- |
| `true`가 아닌 `note` | `<at>: note must be true` |
| 한 항목의 `note`와 `activity` | `<at>: a status is an activity or a note, not both` |

tab의 note는 그 plugin의 status 중 선언 순서로 `note`를 선언하고 tab의 surface가 등록한 첫 status의 값이다. workbench는 activity status처럼 이것을 따르며([tab의 activity](#tab의-activity)), 1자에서 16자의 text도 `null`도 아닌 값은 note를 주지 않고 error display path로 source `note <tab>`과 함께 `<plugin> exposes <status> on tab <tab>: note value <value> is not a text of 1 to 16 characters`를 보인다. 값이 `null`인 status는 surface가 등록하지 않은 status처럼 note를 주지 않으므로 뒤의 status가 note를 준다. 다른 형태의 첫 값은 note를 주지 않으며 뒤의 status가 그것을 대신하지 않는다. `docs/spec/cases/tab-notes.json`의 공유 case가 tab의 note를 정하고, page, mygo, gpuikit workbench가 그것을 지킨다. `core.layers`는 각 layer의 tab의 note를 `note`(text 또는 `null`)로 나열하고, 상태줄이 이것을 그린다([레이어 아이콘](external-sidebars.ko.md#레이어-아이콘)).

## Tab의 activity

tab의 activity는 그 plugin의 status 가운데 `activity`를 선언한 것들을 각각 그 tab의 surface에서 읽어 얻은 activity 중 가장 높은 것이다. 값이 activity인 status는 그 activity를 주고, 값이 `null`인 status는 아무것도 주지 않는다. surface가 등록하지 않은 status는 아무것도 주지 않으므로, surface가 시작하지 않았거나, unload되었거나([메모리 절약](plugins.ko.md#메모리-절약)) 끝난 tab은 activity가 없다. 어떤 status도 activity를 주지 않는 tab은 activity가 없다.

activity도 `null`도 아닌 값은 plugin의 오류다. 그 값은 activity를 주지 않고, workbench는 문구 `<plugin> exposes <status> on tab <tab>: activity value <value> is not one of attention, running, failed, idle`을 오류 표시 경로로 창의 오류 banner에 출처 `activity <tab>`로 보인다. `<value>`는 각 객체의 member를 모든 수준에서 이름의 code point 순서로 두고 [값 글의 형식](program-state.ko.md#값-글의-형식)으로 쓴 그 값의 JSON 문구이며, 그 까닭은 [program state](program-state.ko.md#값)가 밝힌다. 문구는 tab의 status 가운데 선언 순서로 처음인 그런 status가 정하고, 오류는 tab의 status들이 다시 올바른 값을 보고하거나 tab이 창을 떠나면 거두어진다.

workbench는 자기 창의 project들의 각 tab의 그런 status를 그 surface의 watch로 따른다([전달](exposure.ko.md#전달)). watch는 값의 변화마다 보낸다. workbench는 timer로 값을 읽지 않는다. layout, project, surface의 등록이 바뀔 때 watch를 시작하고 끝내며, watch가 값을 보낼 때마다 activity를 다시 얻는다. 창의 layout을 떠난 tab은 그 surface에 요청을 보내지 않고 follow를 끝낸다. 그 tab의 surface는 닫히고 닫힘이 surface의 watch를 끝내며, release는 host가 surface를 제거할 때 1003으로 끝내는 요청이 되기 때문이다. 남아 있는 tab의 plugin이 따르던 status를 더 이상 선언하지 않으면 그 status의 watch를 release한다. watch는 workbench가 그 tab에서 그 status의 follow를 끝낸 뒤에 값을 보낼 수 있다. watch의 끝과 surface가 이미 보낸 값이 relay에서 엇갈리기 때문이다. workbench는 모든 watch를 스스로 시작하므로, tab에서 따르지 않는 status의 값은 이 경우 말고는 workbench에 오지 않는다. 그런 값은 late이다. workbench는 그 값을 버리고 activity와 program state를 바꾸지 않으며 error를 보이지 않고, tab과 status를 담은 event `workbench.status.late`를 application log에 쓴다([catalog](logging.ko.md#catalog)). 그래서 plugin이나 사용자의 결함을 가리키지 않는 error 없이도 버림을 관찰할 수 있다.

plugin이 `background`를 선언하고 surface가 mount되지 않은 tab은 [background session](plugins.ko.md#background-sessions)에서 program을 실행하며, 어떤 surface도 그 status를 보고하지 않는다. 그때 workbench는 session의 sidecar가 보내는 event `activity`([background session messages](persistent-services.ko.md#background-session-messages)), 즉 같은 session의 mount된 surface에 대해 plugin이 선언한 activity status가 보고하는 수준에서 tab의 activity를 얻고 마지막 값을 지닌다. timer로 값을 읽지 않는다. activity도 `null`도 아닌 값은 activity를 주지 않고, workbench는 문구 `<sidecar> reports activity on tab <tab>: activity value <value> is not one of attention, running, failed, idle`을 `<value>`를 위와 같이 써서 오류 표시 경로로 출처 `background activity <tab>`로 보이며, 뒤의 올바른 값이나 background session의 끝이 그것을 거둔다. 이 출처는 surface의 status의 출처 `activity <tab>`와 다르다. session과 surface는 오류가 따로 시작하고 끝나는 두 송신자이므로, 한 송신자의 올바른 값은 그 송신자의 오류만 거둔다. tab은 첫 event 전에는 activity가 없고, 값은 tab의 surface가 mount되거나 tab이 창을 떠나 background session이 끝날 때 끝난다. 그 뒤에는 mount된 surface의 status가 출처다.

## Card, group card, space의 activity

각 holder는 자기가 담은 것 중 가장 높은 activity를 가지며, 담은 것 중 activity가 있는 것이 없으면 activity가 없다:

- content card는 자기 tab들을 담는다.
- group card는 자기 member, 곧 content card와 group card를 담으므로, 바깥 group card는 그 안 group card들의 activity를 담는다([group card](groups.ko.md#모델)).
- space는 자기 layout의 card들을 담는다.

창은 자기가 가진 project들의 tab에서 이 activity들을 얻는다. 그 project들은 창이 연 project들로, 그 tab들은 창의 surface로 남고([메모리 절약](plugins.ko.md#메모리-절약)), 보이는 space는 저장된 layout 대신 그린 layout을 쓴다. project의 surface는 그 project를 가진 창의 surface이므로 다른 창은 그것을 얻을 수 없다. `docs/spec/cases/activity.json`의 공유 case `windows`가 tab의 activity를 그 status들에서, 각 project의 space들의 activity를 저장 형식([저장](groups.ko.md#저장))의 layout에서 정하고, `packages/workbench/activity.js`, `packages/workbench-mygo/src/activity.go`, `packages/workbench-gpuikit/src/activity.rs`가 그 case를 실행한다. 창은 project의 activity를 얻지 않는다.

## Project의 activity

application은 자기 project들의 activity 기록 하나를 host에 창별이 아니라 project별로 가진다. project는 자기 space들, 곧 보이는 space와 보이지 않는 space 중 가장 높은 activity를 가지며, 기록은 activity가 있는 project만 `{activity, spaces}`로 나열한다. project는 어느 창이 그것을 가지든, 다른 project와 창을 나누든 자기 창을 따로 가지든 모든 창에서 같은 값을 주며, 이 기록이 project의 activity를 얻는 유일한 곳이다.

project를 가진 창은 그 space들의 activity가 바뀔 때마다 host call `projectActivity({id, spaces})`로 그것을 알린다. `spaces`는 activity가 있는 project의 각 space를 case `windows`가 얻는 대로 `{activity, cards, groups}`에 대응시키고, 빈 `spaces`는 project를 기록에서 뺀다. host는 다음 문장으로 알림을 거절하고 기록을 바꾸지 않는다:

| 발견한 것 | 문장 |
| --- | --- |
| project id가 아닌 `id` | `invalid project id` |
| project를 가지지 않은 창 | `project <id> is not owned by this window` |
| activity가 아닌 space의 `activity` | `project <id> space <space>: activity <value> is not one of attention, running, failed, idle` |
| activity가 아닌 `cards`의 값 | `project <id> space <space> card <card>: activity <value> is not one of attention, running, failed, idle` |
| activity가 아닌 `groups`의 값 | `project <id> space <space> group <card>: activity <value> is not one of attention, running, failed, idle` |

`<value>`는 값의 JSON 문장이다. space들은 식별자의 code point 순서로, 각각 그 `activity`, 다음으로 `cards`와 `groups`를 code point 순서로 검사한다. host는 project를 알린 창이 그 project를 놓을 때([project](projects.ko.md#프로젝트-식별)), 닫힐 때, 또는 그 page가 끝나거나 새 page가 시작할 때 그 project의 항목을 지운다. activity를 준 surface들이 그와 함께 끝났기 때문이다. 다음에 project를 가진 창은 그 surface들이 보고하면 다시 알린다. 그러므로 한 창을 떠나 다른 창으로 간 project에는 앞 창의 항목이 남지 않고, 지운 project에는 항목이 없다.

기록은 바뀔 때마다 0에서 시작하는 정수 `revision`을 올리고, host는 기록 `{revision, projects}`를 event `project-activity`로 모든 창에 보낸다. 창이 준비를 보고하면(`windowReady`) 그 창에 현재 기록을 보내므로, 새 창은 다른 창들의 project를 가지고 시작한다. 창은 받은 것 중 가장 높은 revision의 기록을 가진다. `docs/spec/cases/activity.json`의 공유 case `records`가 각 알림과 삭제 뒤의 기록을 정하고, `packages/host/go`, `packages/host/rust`의 기록과 browser runtime이 쓰는 `packages/workbench/activity.js`의 기록이 그 case를 실행한다.

## Status

`core.activity`는 activity를 `{projects, tabs}`로 보고한다. `projects`는 application의 project 기록([project의 activity](#project의-activity))으로, 이 창이 가지든 다른 창이 가지든 activity가 있는 각 project에 대해 `{activity, spaces}`를 담고, `spaces`는 activity가 있는 그 각 space에 대해 `{activity, cards, groups}`를 담는다. `cards`는 activity가 있는 space의 각 content card를, `groups`는 activity가 있는 각 group card를 card 식별자로 그 activity에 대응시킨다. `tabs`는 activity가 있는 이 창의 project들의 각 tab을 tab 식별자로 그 activity에 대응시킨다. activity가 없는 holder는 나열하지 않으므로, 어떤 tab도 activity가 없는 application은 `{projects: {}, tabs: {}}`를 보고한다. 창의 project tab, space tab, group header는 `projects`의 activity를, card의 tab은 `tabs`의 activity를 그린다.

## 그리기

각 workbench는 activity가 있는 card의 각 tab(`core.activity.tab`), 각 group header(`core.activity.group`), 각 space tab(`core.activity.space`), 각 project tab(`core.activity.project`)의 이름 바로 앞에 그 activity의 icon을 그리고, activity가 없는 곳에는 아무것도 그리지 않는다. content card는 자기 tab들의 activity를 보이며 자기 icon을 그리지 않는다. 각 icon은 위 element 이름의 image로, 그린 icon마다 element 하나가 workbench 순서로 있고, 그 activity의 한국어 이름을 accessible name과 tooltip으로 가지며, command를 실행하지 않고, `core.activity`가 그 activity를 담는다.

icon은 `packages/workbench/workbench.json`의 선언된 icon `activity-attention`, `activity-failed`, `activity-running`, `activity-idle`로, 16 point view box 위에 있으며, chrome 값 `activity-stroke`의 선으로 그린다. icon과 이름 사이 간격은 모든 holder에서 이름 글자 크기의 같은 비율이다: icon의 너비와 높이는 그 크기의 `activity-icon-em`, 간격은 `activity-gap-em`이고, tab과 group header는 card tab 글자 크기(`card-tab-at-base`, 디자인 `.card-h`의 카드 헤드 글자), space tab과 project tab은 control 글자 크기를 쓴다. group header는 icon 옆에서 이름의 시작 padding을 빼서 그 간격만 남긴다. activity의 이름은 같은 파일의 `activities`다. space tab과 project tab은 이름처럼 frame text 배율을 따르고, column의 project tab은 icon과 이름을 함께 가운데에 둔다:

| Activity | Icon | 색 | 이름 |
| --- | --- | --- | --- |
| `attention` | 느낌표가 든 고리 | `focus` | 확인 필요 |
| `failed` | 가위표가 든 고리 | `fail` | 실패 |
| `running` | 삼각형이 든 고리 | `rail` | 실행 중 |
| `idle` | 고리 | `muted` | 유휴 |

icon은 정적이다. activity가 바뀌면 다음 icon을 한 번 그리고, 어떤 icon도 움직이지 않으므로, activity가 바뀌지 않는 동안 activity는 frame에 일을 더하지 않는다. 각 activity는 모든 theme과 mode에서 자기 색을 가진다: theme은 `focus`, `rail`, `muted` 옆에 `fail`을 선언하고, 네 색은 서로 다르다.
