# 예제 모델

[English](example-model.md)

독립 창 선언·배치·연결·레일 경계선 계약은 [외부 창 사이드바](external-sidebars.ko.md)에 정의한다. 카드 내부 변 계약은 독립적으로 유지한다.

예제 애플리케이션은 프로젝트, 스페이스, 탭을 관리한다. 배치 라이브러리는 카드 좌표를 관리한다.

| 객체 | 내용 |
| --- | --- |
| 프로젝트 | 루트 경로, 이름, 색상, 스페이스 |
| 스페이스 | 카드 배치, 포커스 카드, 레일 너비, 탭 |
| 카드 | 배치 슬롯, 선택적 픽셀 크기, 탭 |
| 탭 | 플러그인, 제목 |

[프로젝트 계약](projects.ko.md)에 디렉터리 식별, 영구 저장, 설정 상속, 시작 프로젝트, 프로젝트 창을 정의한다. 스페이스 전환 시 현재 애플리케이션 상태를 기록하고 `Soksak.replace()`로 선택한 스페이스를 복원한다.

추가·분할 버튼은 새 탭의 플러그인을 선택한다. 카드 중앙에 탭을 드롭하면 해당 카드에 추가하고, 카드 변에 드롭하면 인접 공간을 생성한다. 카드의 유일한 탭을 이동하면 카드를 이동한다.

플러그인은 표면을 플러그인 안의 문서인 `{page}`로 선언하고 사이드바 섹션을 선언한다. 페이지는 문서 영역에 웹 문서를 표시한다. 선언 파일은 [플러그인 명세](plugins.ko.md)에 정의한다. 설정은 섹션 세트와 왼쪽 사이드바·플러그인 카드 왼쪽 사이드바·오른쪽 사이드바의 세트 할당을 저장한다.

카드는 내용과 상·하·좌·우 각 변에 최대 하나의 사이드바를 가진다. 카드 사이드바의 상태와 명령 경로는 하나다. 좌·우는 카드 머리 아래에서 카드 아래 끝까지 이어진다. 그 사이의 내용 열은 위에서 아래로 위 사이드바, 내용, 아래 사이드바, 내용 발을 담는다. [워크벤치 순서](exposure.ko.md#워크벤치-status)에서 카드의 면은 어떤 순서로 보였든 위, 아래, 왼쪽, 오른쪽으로 놓인다. `core.card.sidebar.grip` 같은 면의 element와 `core.sidebars`의 항목이 그 순서를 따른다. 창 사이드바는 카드의 면이 아니다. 그 자리는 root level의 카드이므로 창 사이드바는 `sidebarOrder`가 배치한 자리의 reading order로 카드들 사이에 놓이고([그룹](groups.ko.md#모델)), `core.sidebars`의 항목과 사이드바를 차례로 묻는 모든 질문(예: 사이드바의 수정된 섹션 확인)도 그 워크벤치 순서를 따른다. 카드 머리는 도구 앞에 카드가 보이는 면마다 사이드바 컨트롤(`core.card.sidebar.fold`)을 위, 아래, 왼쪽, 오른쪽 순으로 하나씩 둔다. 각 컨트롤은 그 면의 `core.card.sidebar.toggle`을 실행하고 면이 펼쳐진 동안 눌린 상태이며, 면이 접혀도 머리에 남으므로 접힌 면을 거기서 다시 펼친다. 카드 사이드바는 상태 줄을 그리지 않는다. 세트는 방 보드(`Main.dc.html` `.members`)의 멤버 열이 목록으로 끝나듯 카드 아래 끝에서 끝난다. 사이드바의 notice(예: 불러오지 않은 플러그인의 경고, [없는 플러그인](plugins.ko.md#없는-플러그인))는 토스트와 알림 센터에 보인다([사이드바 알림](notifications.ko.md#sidebar-notice)). 내용 발(`core.card.status`)은 활성 탭의 플러그인이 알린 하단 글([탭 알림](plugins.ko.md#탭-알림))과 그 뒤에 공간이 부족해 접힌 면을 보이고, 카드 아래 끝에서 내용 열만 차지하며 카드 아래 끝까지 이어지는 좌·우 사이드바 사이에 놓인다. 내용 발은 한 줄이다. 활성 탭의 surface 상태, 그 오류, 탭의 작업 오류는 발과 함께 줄어들고 들어가지 않으면 줄임표로 잘리며, 각 오류는 글 전체를 tooltip으로 가지고, 오류 표시는 오류가 나타날 때 그것을 애플리케이션 로그에 쓴다. 명시적 세트는 활성 플러그인의 기본값보다 우선하며 탭이 바뀌어도 유지된다. 명시적 세트가 없으면 플러그인 기본값을 사용한다. 명시적이든 link로 정해지든 그 세트를 유효 세트가 갖고 있지 않은 변은 열리지 않는다. 그 변에는 사이드바, 머리 버튼, 공간이 없고 창의 나머지는 그대로 그려지며, 선택은 남아 그 세트가 돌아오면 다시 적용된다. `core.card.sidebar.set {card, side, set}`은 알려진 세트, 해당 변을 끄는 `off`, 명시적 선택을 지우는 `inherit`을 받는다. `core.card.sidebar.toggle {card, side}`과 `core.card.sidebar.size {card, side, size}`는 기본값에서 유도한 세트를 명시 지정으로 바꾸지 않고 독립적인 접힘·크기를 저장한다. `core.card.sidebar.show {card, side, shown}`은 한 변의 요청된 접힘을 `shown`이 이름하는 상태, 곧 `true`면 열림, `false`면 접힘으로 정하고 `core.card.sidebar.toggle`처럼 저장한다. 비교는 요청된 상태(`requestedCollapsed`)와 하므로 이미 그 상태인 호출은 아무것도 바꾸지 않고, 공간이 모자라 접힌 변은 공간이 허락할 때까지 접힌 채로 남는다. 그 변에 사이드바가 없는 card는 `card <id> has no <side> sidebar`로, `true`나 `false`가 아닌 `shown`은 `shown must be true or false`로 거부된다. 카드 크기는 유지하며 내용은 남은 영역을 채운다. `core.grid`는 유효한 각 변을 `sidebars`로 보고한다. 분리된 inset 사이드바, panel 명령, 중복 왼쪽 열을 제거한다.

카드 배치는 변을 키로 사용하는 `data.sidebars`에 저장한다. 각 항목은 명시적 `set`, `size`, 불리언 `collapsed`를 가질 수 있다. `set`이 없으면 활성 플러그인의 기본값을 유도하며 `off`는 해당 변을 끈다. `inherit`은 명시적 세트만 지우고 배치는 유지한다. 지정된 세트의 부재, 잘못된 저장 필드·값, 오래된 `data.sidebar` 또는 `data.panels`는 명시적 오류를 낸다. 마이그레이션이나 조용한 제거는 없다. 접기는 섹션 내용만 숨기고 입력 영역이 있는 경계선 손잡이를 유지한다. 정적 잔여 폭·손잡이 영역 검사는 전체 제스처 인수와 별개다. 고정 외부 사이드바와 활성 플러그인 오버라이드는 외부 창 계약을 따르며 기존 flow/pin 위치 경로는 제거했다.

카드 사이드바 경계선은 포인터를 누를 때의 사이드바 크기에 방향별 포인터 이동량을 더한다. 왼쪽·위쪽은 카드 중앙 방향으로 커지고 오른쪽·아래쪽은 반대 방향으로 커진다. 반대편 사이드바와 카드 머리·발은 이동량에 포함하지 않는다. 크기는 선언된 사이드바 범위로 제한한다. 접힌 변을 끌면 접힌 크기에서 시작해 포인터가 최소 크기에 이를 때 변을 열므로 경계는 포인터 아래에 있다. 끌기는 크기와 펼침 선택을 저장한다. 끌기 없는 클릭은 저장된 선택과 관계없이 열려 보이는 변을 접고 접혀 보이는 변을 연다. 경계선 입력 상자는 사이드바 안쪽 변의 내부에 있으며 잘리는 부모 밖으로 나가거나 중심이 네이티브 표면 위에 놓여서는 안 된다. 상자의 두께는 `divider`다. 접힌 변은 `bw` 선을 포함해 `divider` 두께이므로, 거기서는 상자가 선 안쪽의 자리 `divider - bw`를 차지한다.

브라우저 애플리케이션은 네이티브 표면을 모사한다. 브라우저 검사는 네이티브 합성을 검증하지 않는다. 네이티브 인수에는 [검증 절차](../operations/examples.ko.md)의 호스트 검사가 필요하다.

`plane.js`는 카드·탭 동작, `compositor.js`는 표면 사각형 측정·예측, `host.js`는 네이티브 요청, 각 애플리케이션의 `runtime/index.js`는 해당 런타임의 전송, `environment.js`는 애플리케이션의 플러그인과 기본값 로드를 담당한다. `settings-ui.js`는 설정 DOM을 관리하고 `card.js`는 `overlay.html`과 공통으로 사용하는 입력을 처리한다.

## 카드 탭

새 탭은 스페이스의 다음 번호로 이름 `탭 <n>`을 받고, layout은 그 이름을 plugin의 mark 없이 탭의 `title`로 저장한다. `core.grid`는 그것을 `title`로 알린다. 탭 줄, 탭 목록, 저장하지 않은 변경에 대한 질문은 plugin의 mark(load되지 않은 plugin은 `?`), 공백, 이름을 그리며, surface가 알린 제목은 둘을 대신한다. 각 workbench는 탭 줄, 탭 목록, 스페이스 앱 목록에서 그 글자를 한 function으로 그리므로, 탭은 수정된 탭의 mark와 함께 셋에서 같은 글자를 보인다. 목록의 항목은 icon 자리에 plugin의 icon을 보이고 두 번째 mark는 보이지 않는다. Mark는 이름이 아니라 그림의 일부이므로, 알린 제목이 없는 message의 보낸 쪽처럼 다른 부분이 읽는 이름은 저장된 이름뿐이다([injected message](messaging.md#injected-message)).

카드 머리의 탭은 plugin의 탭 이름이나 surface가 알린 제목을 보인다. 탭은 최대 200 point 너비이므로 긴 제목 하나가 탭 줄의 너비를 다른 탭에게서 빼앗지 않는다. 맞지 않는 이름은 CSS `text-overflow: ellipsis`가 한 줄을 자르듯이 말줄임표 `…` 옆에 들어가는 만큼의 앞 글자를 남기고 `…`로 끝난다: 첫 글자는 말줄임표로 바뀌지 않고 자리의 끝에서 잘리므로, 자리가 첫 글자와 말줄임표보다 좁은 탭은 mygo에서도 page에서처럼 말줄임표 없이 잘린 첫 글자를 보인다. 탭의 tooltip이 이름 전체를 보인다. focus는 카드만 보인다. focus된 카드를 포함해 모든 카드의 활성 탭은 방 보드(`Main.dc.html`)의 디자인 `.tab.on`처럼 채움 `bg`와 theme 테두리 너비의 `rule` 테두리를 받고, 어떤 탭도 focus 색을 그리지 않는다. 그래서 focus된 카드는 테두리 하나만 보이고 탭에 두 번째 테두리를 그리지 않는다. 테두리는 탭 안쪽에 그려지므로 이름의 자리를 줄이지 않는다([card 묶음](components/card.json)의 부품 `cardTab`). 예전 규칙은 focus된 카드의 활성 탭에도 focus 테두리를 그렸다. 보드가 focus를 `.card.sel`에만 그리고 두 테두리가 focus를 겹쳐 보였으므로 이 규칙이 그것을 대신한다. 탭 목록 button(element 이름 `core.card.tab-list`, ≡)은 모든 카드 머리의 시작에 있고 카드의 모든 탭을 나열한다. 전체 화면 카드는 그 자리에 스페이스 앱 button을 보인다. 머리가 좁아지면 먼저 활성 탭만 보이고 다음에는 그것을 자르며, button은 남는다. 머리는 카드의 최소 너비까지 모든 너비에서 활성 탭의 일부를 적어도 `tab-grab-w`, 32 point만큼 남긴다. 이는 누름이 탭을 끌려고 잡는 부분이다. 단계는 머리의 너비와 그 탭들의 너비만으로 정해지며, 어느 탭이 활성이든 같다: 각 조건은 활성 탭 대신 카드에서 가장 넓은 탭을 쓰므로, 탭을 보이는 모든 단계에서 머리가 보이는 활성 탭은 가장 넓은 탭이 맞는 곳에 언제나 맞고, 선택은 단계를 바꾸지 않는다. 카드 도구는 가장 넓은 탭이 그 옆에 더는 맞지 않을 때 ⋯ menu로 접힌다. 단 전체 화면 toggle과 leader mark([group header](groups.ko.md#header))는 header에서 ⋯ 버튼 바로 앞에 남고, header fit은 그것을 그 버튼과 함께 세며, menu는 그것을 담지 않는다(tools `menu`). 머리는 모든 탭이, 또는 가장 넓은 탭과 `tab-peek-w`가 도구 옆에 맞는 동안 모든 탭을 보인다. 남긴 도구와 menu 옆의 자리가 가장 넓은 탭보다 좁고 `tab-min-w`보다도 좁으면 남긴 도구도 menu로 접히고 탭 뒤에는 ⋯만 남으므로(tools `all`), 다른 control이 탭보다 먼저 접힌다. 머리는 ⋯ 옆의 자리가 가장 넓은 탭보다 좁고 `tab-grab-w`보다도 좁을 때에만 활성 탭을 뺀다. 보이는 탭의 [탭 오버레이](plugins.ko.md#탭-오버레이) 토글은 tab strip 뒤에 서고, 위의 모든 단계는 그것을 머리의 lead와 함께 센다(overlays `bar`). 그것과 함께 ⋯ 옆의 자리가 가장 넓은 탭보다 좁고 `tab-grab-w`보다도 좁으면 토글은 ⋯ menu로 접히고(overlays `menu`), 머리는 탭 뒤에 ⋯만 보이며(tools `all`), 활성 탭은 토글 없이 ⋯ 옆의 자리가 가장 넓은 탭보다 좁고 `tab-grab-w`보다도 좁을 때에만 빠진다. 그래서 카드의 최소 너비는 탭이 어떤 토글을 가지든 활성 탭의 잡는 부분을 담는다. `core.grid`는 content card의 단계를 `acts`에 `fit`, `tools`, `overlays`로 알린다. 카드의 최소 너비(126 point)와 layout의 최소 높이(96 point)는 그 부분을 담는다: 카드의 두 border, 양쪽의 머리 padding `card-head-pad`, 강조점 `u-3`과 그 뒤의 gap, 선두 버튼 ≡(`card-button`), 두 gap `card-head-gap`, ⋯(`card-button`), `tab-grab-w`가 126 point를 차지한다. `docs/spec/cases/layout/head.json`의 layout case가 머리의 측정 폭에서 이 단계를 기술한다.

## 카드 도구

카드 도구는 카드 머리에 이 순서로 서고, 각각 두 workbench가 읽는 `packages/workbench/workbench.json`의 `cardTools` 항목 하나로 이름을 가진다.

| 도구 | Element | 이름 |
|---|---|---|
| 탭 추가 | `core.card.add` | 탭 추가 |
| 좌우로 나누어 새 card를 오른쪽에 둔다 | `core.card.split-x` | 좌우로 분할 |
| 상하로 나누어 새 card를 아래에 둔다 | `core.card.split-y` | 상하로 분할 |
| 오른쪽으로 새 group으로 분할. 그 group이 성공하는 동안 켜진다([group card](groups.ko.md#header)) | `core.card.group-x` | 그룹으로 좌우 분할 |
| 아래쪽으로 새 group으로 분할. 그 group이 성공하는 동안 켜진다 | `core.card.group-y` | 그룹으로 상하 분할 |
| 카드를 그 level의 leader로 정하기. member가 둘 이상인 level에서 보이고 leader에서 눌려 있다 | `core.card.leader` | 리더로 정하기 |
| 전체 화면 | `core.card.fullscreen` | 카드 전체 화면, 카드가 전체 화면인 동안은 카드 배치 복원 |
| 닫기 | `core.card.close` | 카드 닫기 |

도구의 tooltip과 접근성 이름은 그 이름이며 동작을 설명하지 않는다. 꺼진 도구는 대신 구분 기호 없이 그 이유를 말한다. 어느 이웃도 채울 수 없는 닫기는 이 자리를 빈틈없이 메울 이웃이 없어 닫을 수 없다를, 전체 화면 카드에서 배치를 바꾸는 도구는 전체 화면에서는 배치를 바꿀 수 없다를 보인다. ⋯ menu는 켜진 도구를 tooltip이 가진 이름 그대로, 그 버튼의 icon과 함께 나열한다. `core.card.tools {card}`는 ⋯를 누르는 것이므로, 도구를 보이고 ⋯를 보이지 않는 stage `bar`의 header는 꺼진 버튼의 `core.card.menu`를 거부하듯 그것을 `card <id> has no tool menu button`으로 거부하고 아무것도 열지 않는다. 버튼의 command는 사람이 그 버튼을 누를 수 있는 동안에만 동작한다. 카드 머리의 menu의 item은 각각 icon slot에 icon을 그린다. add menu와 split menu의 item은 그 plugin의 icon을, 탭 목록과 스페이스 앱의 item은 그 탭의 plugin의 icon을, 로드되지 않은 plugin이면 icon 없이, 도구의 item은 그 도구의 icon을 그리고, 접힌 overlay 토글의 item은 icon을 그리지 않는다. `core.picker`는 각 item이 icon을 그리는지를 `icon`에 보고한다. Escape, Tab과 Shift+Tab은 [단축키 표](exposure.ko.md#키보드-단축키)가 묶는 대로 열린 menu를 `core.picker.close`로 닫는다. 열린 menu는 keyboard를 쥐고, 그 닫힘은 key, pick, 바깥 press, command 어느 것으로든 menu가 열릴 때 keyboard focus를 쥐었던 element에 그것을 돌려준다. page의 main document는 menu가 자기 web view에서 keyboard를 쥐는 동안 그 focus된 element를 유지하기 때문이다. 전체 화면 카드가 숨긴 카드에 focus를 두면 배치가 복원된다([카드 전체 화면](#카드-전체-화면)). group card의 머리는 그 도구에 같은 이름을 쓰고, 그룹 메뉴라는 이름의 닫기 button은 item 그룹 닫기와 그룹 풀기를 가진 group의 닫기 menu를 연다([group card](groups.ko.md#header)).

card의 도구 줄은 도구마다 갈래를 두지 않고, 도구 표 하나로 card의 hold인 `held(card)`에 대한 규칙 하나를 따른다. `layout-held`는 space의 card나 group card가 전체 화면인 동안 layout을 바꾸는 모든 도구(추가, 분할, 그룹 분할, 리더, 닫기)를 그린 채 그 이유와 함께 비활성으로 둔다. `owned-held`는 card가 어떤 깊이에서든 plugin이 소유한 group의 member인 동안([소유된 그룹](groups.ko.md#소유된-그룹)) 가장 가까운 그런 group의 `tools`가 이름하지 않은 모든 도구를 숨기고, 그 group이 `tools`를 저장하지 않으면 전체 화면을 뺀 모든 도구를 숨긴다. 소유자가 자기 group을 배치하기 때문이다. 숨긴 도구는 그리지 않고 ⋯ menu에도 없으며, 보이는 도구만 가진 head는 같은 fit으로 접는다. 그런 card의 tab 닫기 button도 숨기며, `closable: true`로 저장된 tab은 예외다([소유 member](projects.ko.md#소유-member)). 두 hold는 함께 적용된다. 소유된 card의 보이는 도구도 layout이 묶인 동안 비활성이다. `docs/spec/cases/card-tools.json`이 각 hold에 대한 도구 줄과 tab 닫기 button을 적고, `packages/workbench/card-tools.js`, `packages/workbench-mygo/src/cards.go`, `packages/workbench-gpuikit/src/cards.rs`가 그 case를 실행한다.

카드의 명령인 `core.card.focus`, `core.card.menu`, `core.card.tools`, `core.card.tab-list`, `core.space.apps`, `core.card.fullscreen`, `core.card.close`, `core.card.add-tab`, `core.card.split`은 보이는 스페이스의 plane에 작용한다. 각각은 다른 스페이스의 카드를 포함해 그 plane의 카드를 가리키지 않는 식별자를 `no card <id>`로 거부하고 아무것도 바꾸지 않는다. 워크벤치 case `card.commands.refuse-an-unknown-card`가 각 워크벤치에서 이 글을 검사한다.

`core.card.add-tab`, `core.card.split`, `core.group.create`는 surface가 없는 로드된 plugin을 가리키는 `plugin`을 창이 로드하지 않은 plugin의 거부인 `unknown plugin <id>`로 거부하고 아무것도 바꾸지 않는다. 탭은 그 plugin의 surface이므로 surface가 없는 plugin에는 보여 줄 탭이 없다. 그런 탭은 아무것도 보이지 않고, 저장된 레이아웃은 어느 창도 그릴 수 없는 탭을 갖게 된다. 추가 메뉴는 surface가 있는 plugin만 나열하고, environment의 로드는 그런 plugin의 선언된 탭을 거부하며 ([environment.json](plugins.ko.md#environmentjson)), 이 명령들의 `plugin`은 탭 plugin을 가리키므로, 거부는 그 plugin을 창이 탭 plugin으로 알지 못하는 plugin으로 이름 짓는다. `core.layout.open`도 같은 글로 거부한다 ([레이아웃에 동작하기](cli.ko.md#레이아웃에-동작하기)). 워크벤치 case `card.commands.refuse-a-plugin-without-a-surface`가 각 워크벤치에서 이를 검사한다.

`core.grid.size {card, axis, size}`는 보이는 space의 grid에 있는 카드 하나에 축의 크기를 point로 준다. `x`는 폭, `y`는 높이이며, layout의 `setSize`가 주는 것과 같다([모델](../../packages/soksak/docs/layout.md#the-model)). 크기는 tree에서 그 카드의 것이므로 같은 행이나 열의 다른 카드는 자기 크기를 지키고, 나란한 두 카드 아래의 카드처럼 다른 축의 여러 cut의 칸에 걸친 카드도 다른 카드처럼 그 크기를 받는다. 창은 바뀐 뒤 layout을 저장한다. grid에 없는 카드와 0 이상의 유한한 수가 아닌 크기는 `cannot size <card> on <axis>`로 실패하고 아무것도 바꾸지 않는다. `x`와 `y`가 아닌 축은 parameter 검사([명령 parameter](exposure.ko.md#command-parameters))가 거부한다. case 파일 `docs/spec/cases/grid-size.json`이 이 규칙을 담고, workbench case `grid.size.sizes-the-card-itself`가 각 workbench에서 그것을 돌린다.

## 메뉴

Workbench의 메뉴는 창 위의 선택 레이어 하나다. 더하기와 분할 메뉴, ⋯ 메뉴, 탭 목록, 스페이스 앱, 상태 표시줄의 메뉴, 탭이나 surface의 메뉴, 선택지가 있는 질문이 모두 그렇다. Tree는 region [picker.json](regions/picker.json)이고, 수는 frame factor 1의 point다.

- **Anchor.** 레이어는 자신을 연 버튼의 아랫변에서 6(`u-3`) 아래에 선다. 탭이나 surface의 메뉴는 누른 점을 크기가 없는 anchor로 쓴다. 더하기, 분할, ⋯, 그룹 메뉴와 탭의 변경을 묻는 질문은 오른쪽 변을 버튼의 오른쪽 변에 맞추고, 다른 레이어는 왼쪽 변을 anchor의 왼쪽 변에 맞춘다. 버튼이 더 그려지지 않는 레이어는 열릴 때 버튼이 있던 상자를 쓴다.
- **위쪽.** 레이어가 anchor 아래의 자리보다 높고 위의 자리가 더 크면, 레이어의 아랫변이 anchor의 윗변에서 6 위에 선다. 그래서 상태 표시줄의 메뉴는 자신의 버튼을 가리지 않는다.
- **창.** 레이어는 plane이 아니라 창의 모든 변에서 2(`u-1`) 안쪽에 있다. 들어갈 때까지 anchor를 따라 옮긴다.
- **크기.** 폭은 가장 넓은 줄의 폭이고 168(`w-picker-min`)부터 264(`w-picker`)까지, 항목이 묶음으로 서면 304(`w-picker-grouped`)까지며, 창에서 4를 뺀 폭을 넘지 않는다. 높이는 238(`picker-max-h`) 이하다. 묶음이 있는 레이어는 480(`picker-grouped-max-h`) 이하이고 창에서 24(`u-12`)를 뺀 높이 이하다. 레이어가 선 쪽의 자리보다 높아지지 않는다.
- **내용.** 질문은 맨 위에 있고, 그 아래의 목록이 스크롤되는 동안 그대로 있다. 제목이 없는 탭의 메뉴처럼 질문이 없는 레이어는 첫 항목부터 시작한다. 들어가지 않는 이름은 줄임표로 끝나고 질문은 줄이 바뀐다.

<a id="place-of-a-menu"></a>**메뉴의 자리 정하기.** 이 규칙은 배치 engine 밖에 있고 모든 host가 함께 쓰는 순수 함수 하나다. Anchor의 상자, 레이어의 크기, 창의 크기, `gap` 6, `inside` 2, 맞추는 쪽을 받아 레이어의 상자를 준다. Engine이 먼저 창 없이 레이어만 배치해 그 크기를 얻는다. 묶음이 있는 레이어의 높이는 여기서 창에서 24를 뺀 높이를 넘지 않게 한다. 그다음 engine이 상자 `left`, `top`, `w`, `h` 안에 레이어를 배치하므로, 높이를 잃은 목록은 스크롤된다. 알림 센터의 팝오버도 종을 anchor로, `inside`를 12로 하여 같은 함수로 놓는다([알림 센터](notifications.ko.md#알림-센터)).

```text
w     = min(size.w, window.w - 2 * inside)
below = window.h - inside - (anchor.y + anchor.h + gap)
above = anchor.y - gap - inside
up    = size.h > below and above > below
h     = min(size.h, max(0, up ? above : below))
x     = align is end ? anchor.x + anchor.w - w : anchor.x
left  = min(max(x, inside), window.w - inside - w)
top   = up ? anchor.y - gap - h : anchor.y + anchor.h + gap
```

<a id="dates-and-times"></a>
## 날짜와 시각

Region이 보이는 모든 날짜와 시각은 애플리케이션의 formatter 하나가 시스템의 지역 시간대로 쓴 글이다. Region의 상태는 완성된 글을 담고, tree는 날짜를 조립하지 않는다. Formatter의 형식은 둘이다.

- `day`는 24시간 단위가 아니라 달력의 날을 센다. 오늘, 어제, 2일부터 6일 전까지는 `<n>일 전`, 그보다 이전은 `<M>월 <D>일`이다. 프로젝트를 마지막으로 연 날이 쓴다([프로젝트](projects.ko.md)).
- `instant`는 `YYYY. MM. DD. HH:mm`이다. 24시간제이고 연도를 뺀 모든 칸이 두 자리이며 초가 없다([공유 case](cases/account-times.json)). 계정의 행([계정](plugins.ko.md#accounts))과 디버그 화면의 파일([디버그](debug.ko.md))이 쓴다.

## 빈 카드

탭이 없는 content card는 빈 카드다. 새 space는 빈 카드 하나로 시작하고, 닫을 수 없는 card를 떠나는 마지막 탭은 그 card를 빈 카드로 남긴다([레이아웃 다루기](cli.ko.md#레이아웃에-동작하기)). 빈 카드의 body는 빈 상태를 보이므로, 사람은 빈 body 대신 card에 탭이 없다는 것과 할 일을 읽는다. 빈 상태는 body 가운데에 놓인 줄 열린 탭이 없습니다.와 그 아래의 button 탭 추가(element `core.card.empty-add`)이며, 불러오지 않은 plugin의 placeholder의 component와 theme token을 쓴다([불러오지 않은 플러그인](plugins.ko.md#불러오지-않은-플러그인)). 줄은 body 글자 크기의 muted 글자색이고, button은 placeholder button의 모양이며, 둘 사이에는 body 글자 크기와 `placeholder-gap`의 간격이 있다. 줄은 `workbench.json`의 `cardTools`의 `empty`이고 button label은 `add`이므로, button은 머리의 탭 추가 도구의 이름을 가진다.

- button은 자기 폭에서 label을 한 줄로 지키고, 줄은 body의 폭 안에서 줄바꿈한다. body가 줄, 간격, button을 담기에 낮으면 button만 선다. 그래서 body가 줄이 아니라 button만 담는 최소 크기의 card([최소 크기](groups.ko.md#최소-크기))도 동작을 보인다.
- button은 `core.card.empty-add {card}`를 실행한다. 이 명령은 card의 추가 menu를 button 아래에 열고, 거기에 열려 있으면 닫는다. 추가 menu는 머리의 탭 추가 도구가 여는 menu이며 item이 같다. 고르면 고른 plugin의 탭이 card에 더해지고, card는 빈 상태 대신 그 탭을 보인다. 머리의 도구는 그대로다. 좁은 머리는 그것을 ⋯ menu로 접지만 body는 button을 지킨다.
- card가 전체 화면인 동안 button은 꺼지고, 머리의 탭 추가 도구처럼 tooltip이 배치 도구의 이유인 전체 화면에서는 배치를 바꿀 수 없다를 말한다. 켜진 button은 label이 동작을 말하므로 tooltip이 없다.
- 모든 탭이 [레이어](plugins.ko.md#layers)의 탭인 card는 그 탭들을 가졌으므로 빈 카드가 아니지만, 그리는 탭이 없으므로 body에 빈 상태를 보이고 그 button은 빈 카드에서처럼 동작한다.
- `core.card.empty-add`는 그리는 탭, 곧 레이어 탭이 아닌 탭을 가진 card를 `card <id> is not empty`로, group card나 plane에 없는 card를 `no card <id>`로, 전체 화면 layout을 `core.card.menu`의 거부로 거부한다.
- 빈 카드에서 키보드는 워크벤치에 머문다([키보드 포커스](exposure.ko.md#키보드는-focus-ring을-따른다)). `Tab` 키는 button에 서고, `Return`이나 `Space`가 그것을 누른다.

`docs/spec/cases/empty-card.json`이 card의 body가 보이는 것을 밝히고, `packages/workbench/card-tools.js`, `packages/workbench-mygo/src/cards.go`, `packages/workbench-gpuikit/src/cards.rs`가 그 case를 실행한다.

## 카드 전체 화면

카드 머리에는 닫기 X 바로 앞에 전체 화면 토글이 있다. `core.card.fullscreen {card}`은 내용 카드를 일반 배치와 작업 영역 전체 사이에서 전환한다. element 이름은 `core.card.fullscreen`이며 접근성 이름을 명시하고 전체 화면 중에는 창 머리의 눌린 토글처럼 초점 색으로 복원 아이콘을 표시한다. `core.grid.fullscreen`은 표시된 카드 ID 또는 null을 보고하며 각 카드는 전체 화면 여부를 보고한다. 전체 화면은 저장 배치를 변경하지 않는 일시적 표시 상태다. 다른 카드와 살아 있는 표면은 폐기하지 않고 숨긴다. 숨은 카드는 머리도 pane도 보이지 않으므로 `core.grid`는 그 `acts`와 `pane`을 null로 알리고, 보이는 카드의 pane은 그것 없이 센다. 같은 토글로 모든 원래 카드 기하와 상태를 복원한다. 작업 영역의 크기를 바꿔도 전체 화면을 유지한다. 카드가 전체 화면인 동안 카드 도구로는 배치를 바꾸지 않는다. 추가, 분할, 닫기 button은 제목 `전체 화면에서는 배치를 바꿀 수 없다`로 꺼지고([카드 도구](#카드-도구)), `core.card.menu`, `core.card.add-tab`, `core.card.split`, `core.card.close`는 `card <id>: the layout does not change while card <fullscreen card> is fullscreen; restore the arrangement first`로 거부된다. 탭 끌기는 움직일 때 일반 표시를 복원하고, 다른 카드를 선택하면 일반 표시를 복원한다. 잘못된 카드와 사이드바 전용 카드는 명시적으로 실패한다. OS 창 상태는 바뀌지 않는다. 카드 머리 아래 선은 모든 seam 모드에서 테마의 line 색을 쓰며, 디자인 `.card-h`가 그리는 그대로다(docs/design/settings-projects-plugins.html). 카드가 전체 화면인 동안 그 머리는 스페이스 앱 버튼(element 이름 `core.card.space-apps`)으로 시작하고, 자기 탭 목록 버튼은 보이지 않는다. 스페이스 목록이 그 탭을 담기 때문이다. 버튼은 `core.space.apps {card}`를 실행해 `스페이스 앱 N개`라는 제목의 선택 레이어를 연다. 레이어는 스페이스의 모든 탭을 내용 카드마다 한 묶음으로 나열한다. 묶음은 배치의 slicing tree를 판의 처음부터(왼쪽과 위 먼저) 따르고, 묶음 제목은 그 카드를 채운 스페이스 카드 지도를 그리고 `카드 N`이라 이름 붙이며 tree 안의 깊이만큼 들여쓴다. 그래서 같은 자르기 아래의 카드는 같은 깊이에 선다. 카드의 깊이는 그 위에서 나열된 카드 둘 이상을 나누는 자르기의 수에서 하나를 뺀 값이다. 다른 kid가 창 사이드바만 담는 자르기는 나열된 카드를 나누지 않고, 그 자르기의 들여쓰기는 목록에 없는 단계를 보이게 된다. outline이 보이는 단계만큼만 항목을 들여쓰는 것과 같다. 각 제목 아래에 그 카드의 탭이 플러그인 표시와 이름으로 나오고, 보이는 탭은 active로 표시된다. 제목과 항목의 아이콘 칸은 너비, 왼쪽 안쪽 여백, 간격이 같아서 같은 깊이에서 아이콘이 한 열에 서고 이름이 같은 x에서 시작하며, 로드되지 않은 플러그인의 항목도 빈 아이콘 칸을 둔다. `core.picker`는 각 항목의 카드를 `group`으로, 제목을 `groups`(`id`, `name`, `depth`)로 보고한다. 제목과 항목의 아이콘과 이름은 element 이름 `core.picker.group-icon`, `core.picker.group-name`, `core.picker.item-icon`, `core.picker.item-name`을 가지고, 상태 `core.picker`는 `columns`(`{groups, items}`: 제목과 항목마다 아이콘과 이름의 x. 선택 레이어의 왼쪽 가장자리 기준)를 보고한다. 네이티브 뷰가 그리는 동안 메인 문서는 선택 레이어를 숨기므로 열은 선택 레이어가 열릴 때 재어 두고 창 검사가 상태에서 읽는다. 다른 카드의 탭을 고르면 전체 화면이 그 카드로 옮겨 가고 그 탭을 보인다. 전체 화면 카드의 탭을 고르면 그 탭을 보인다. 선택은 전체 화면을 유지한다.

카드 사이드바의 펼침은 저장된 선택과 실제 공간 조건으로 결정한다. 한 축의 공간은 카드 크기에서 테두리(높이는 머리와 발도), 콘텐츠의 현재 레이아웃 최소 크기(선언된 metric에서 너비 126포인트, 높이 96포인트, docs/spec/groups.ko.md#최소-크기), 선택으로 접은 변마다의 손잡이를 뺀 크기다. 저장된 크기가 공간에 들어가는 열린 변은 그 크기로 보인다. 들어가지 않으면 저장된 크기 비율대로 줄여 보인다. 그러면 선언된 사이드바 최소 크기보다 작아지는 변이 생길 때는, 마지막으로 조작한 변(클릭이나 끌기, 조작 전에는 위나 왼쪽)을 저장된 크기 이하의 들어가는 크기로 보이고 다른 변은 자동으로 접는다. 혼자서도 최소 크기로 들어가지 않는 변은 자동으로 접는다. 폭은 좌·우, 높이는 상·하에 적용한다. 카드 상태 줄은 공간 부족으로 접힌 변을 알린다. 접힌 변은 선언된 손잡이 폭만 사용하고, 그 가운데에 변을 따라 6포인트 간격으로 놓인 지름 3포인트의 점 세 개만 grip 색(hover와 누름에서는 active grip 색)으로 그려 카드 divider의 막대 grip과 구별한다. 접힌 띠가 카드 divider 옆에 있으면 입력은 카드의 바깥 테두리에서 나뉜다. 그 테두리까지의 카드 사이 간격은 경계를 옮기는 divider(`core.divider`)의 것이고, 카드 안의 띠는 누르면 면을 펼치거나 접고 끌면 크기를 정하는 사이드바 컨트롤(`core.card.sidebar.grip`)의 것이다. 열린 면의 세트는 그 컨트롤의 띠 앞에서 끝난다. section view는 문서 위의 native view이므로 띠를 덮기 때문이다. divider는 간격이 라이브러리의 잡기 크기 11포인트보다 좁을 때만 입력을 그 크기로 넓히고, 그때는 넓힌 만큼의 카드 가장자리도 가지며 그 가장자리의 카드 native view 위도 여기에 든다. 잡기 영역은 Wails와 Tauri host에서 page의 window overlay이고 mygo host에서 native view를 덮는 element이므로([surface host container](native-surfaces.ko.md#surface-host-container)), 그곳의 press, cursor, `host.hit`은 divider의 것이다. 잡기 영역의 점을 워크벤치의 어느 컨트롤, 곧 divider와 사이드바 컨트롤 중 무엇이 받는지는 모든 native view 바깥의 점에서처럼 워크벤치가 정한다. 변을 따라 긴 선은 그리지 않는다. 그런 선은 카드 경계가 하나 더 있는 것처럼 보이기 때문이다. 전체화면·크기 변경·배치 복귀에서 매번 조건을 다시 계산한다. 세트·크기·사용자가 저장한 접힘 선택은 변경하지 않는다. core.grid는 실제 collapsed, requestedCollapsed, autoCollapsed, collapseReason과 shownSize(보이는 크기, 접힌 변은 null)를 공개한다. 공간이 생겨도 사용자가 접은 변은 접힌 상태를 유지한다.
