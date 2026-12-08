# Sidecar fixture

`fixture.go`는 control 파일의 지시대로 sidecar wire를 수행하는 native 프로그램이며, host 테스트가 모든 시스템에서 sidecar 실행 파일로 사용한다. 이 프로그램은 저장소 workspace 밖의 독립 Go module(옆의 `go.mod`)이다. 테스트 실행은 이것을 `GOWORK=off`로 한 번 빌드해 임시 폴더에 `fixture`(Windows에서는 `fixture.exe`)로 둔다. 각 테스트는 선언된 sidecar마다 폴더를 만들고, 그 안에 sidecar의 프로그램 파일 이름으로 프로그램을 copy하며, 같은 폴더에 `control` 파일을 쓴다. 프로그램은 첫 argument 옆이 아니라 시스템이 process의 프로그램으로 가리키는 프로그램 파일 옆의 `control`을 읽는다. host는 program run이 선언된 이름으로 프로그램을 시작하듯 다른 첫 argument로 프로그램을 시작할 수 있기 때문이다(docs/spec/native-surfaces.md#program-runs). 프로그램은 파일의 연산을 순서대로 수행한 뒤 표준 입력에서 읽은 줄에 응답한다. 연산, 오류 형식, Windows에서 다른 점(signal, FIFO 대신 named pipe, 자기 group의 job을 떠날 수 없는 process)은 `fixture.go` 맨 위에 나열되어 있다. control 파일의 줄은 테스트가 판정하는 host 코드의 입력 데이터이므로, host는 프로그램이 쓰는 모든 줄을 처리해야 하며, 이 프로그램은 sidecar 구현이 아니다.

`fixture.sh`는 같은 control 언어의 POSIX sh 형태다. Rust host 테스트가 `fixture.go`도 빌드할 때까지 이것을 link하며, 그때 제거된다.
