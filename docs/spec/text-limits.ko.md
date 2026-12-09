# 텍스트 한도

[English](text-limits.md)

이 명세는 다른 모든 명세가 텍스트 길이를 세는 단위와, 그 명세들이 정한 한도의 목록을 소유한다. 각 한도는 값과 이유와 함께 자기 field의 절에 그대로 있고, 이 명세는 그 값을 어떻게 세는지 정한다.

## 단위

명세는 사람이 읽거나 쓰는 텍스트의 한도와 자르기의 길이를 글자 수로 적고, 글자 하나는 Unicode scalar value 하나다. 이모지처럼 기본 다국어 평면 밖의 글자는 사람이 읽는 대로 하나로 세고, 자르기는 그것을 쪼개지 않는다. 모든 host, 워크벤치, 명령줄, plugin SDK가 같은 방식으로 센다.

플랫폼이나 다른 program이 정한 한도는 그 플랫폼의 단위로 세고, 그 문장이 단위를 적는다. Windows의 경로, application identifier, 알림 tag는 Windows API처럼 UTF-16 code unit으로 세고, Claude Code가 작업 디렉터리에서 만드는 folder 이름은 JavaScript 문자열의 UTF-16 code unit으로 센다.

`[a-z0-9-]` 식별자처럼 ASCII 글자 형식의 한도는 글자 하나가 1 byte, UTF-16 code unit 하나, Unicode scalar value 하나여서 단위에 따라 달라지지 않는다. 관찰한 길이나 만들어지는 식별자의 고정된 형식처럼 사실이나 예를 말하는 글자 수는 한도가 아니다.

## 목록

[`text-limits.json`](text-limits.json)은 명세에서 글자 수, Unicode scalar value 수 또는 UTF-16 code unit 수를 적은 문장마다 class를 적는다. `observed`는 사실이나 예, `ascii`는 ASCII 글자 형식, `platform`은 단위와 함께 적은 플랫폼의 한도, `text`는 사람이 읽는 텍스트의 한도나 자르기, `plugin`은 plugin이 맡는 그런 한도나 자르기로 그 plugin의 저장소(`repository`)와 함께 적고, core case 대신 그 저장소의 test가 replay한다. 그런 plugin은 [글 길이](cases/text-lengths.json)를 같은 bytes로 publish한 plugin API의 `contract/text-lengths.json`에서 case를 읽는다. `text` 한도마다 [글 길이](cases/text-lengths.json)에 그 이름의 case가 있다. 한도는 최대 길이의 텍스트를 받고 하나 더 긴 텍스트를 거절하는데, 글자 a로도, 기본 다국어 평면 밖의 글자로도 그렇다. 자르기는 그런 글자에서도 글자를 쪼개지 않는다. 그 한도를 가진 host가 각각 그 case를 돌린다. Manifest reader, 곧 SDK와 Go, Rust의 sok reader가 확인하는 manifest 한도는 대신 [manifest 검사](cases/manifest-validation.json)에 case가 있다(`manifest`). case 이름마다 기본 다국어 평면 밖의 글자를 최대 개수만큼 가진 manifest는 받고 하나 더 가진 것은 거절하며, 각 reader가 그 파일 전체를 돌린다. 다른 field의 한도를 다시 적는 문장은, 알림의 title과 text 한도를 쓰는 error line 자르기처럼, 같은 절에서 그 한도를 부르고 그 절을 link하며, 그 항목은 그 한도의 파일과 case를 적는다(`of`). 그래서 두 숫자가 따로 바뀌지 않는다. `scripts/check-text-limits.mjs`는 목록과 명세가 같은 한도를 가리키는지, `of`가 있는 항목이 그 한도의 숫자와 절 안의 link를 갖는지, 그리고 `text` 한도마다 case와 replay가 있는지(`--coverage`) 확인한다. pre-commit hook이 돌리는 `--units`로는, SDK, workbench, sok의 source가 UTF-16 encoding, field의 `maxLength`, 한도와 비교하는 JavaScript `.length`로 글을 UTF-16 code unit으로 세면 거절한다. 단, 그 줄이나 위 세 줄의 `platform unit:` 주석이 플랫폼의 단위와 이유를 적었거나, `counts items:` 주석이 목록의 항목을 세는 `.length`라고 표시하면 거절하지 않는다.
