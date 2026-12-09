package host

import (
	"context"
	"encoding/json"
	"fmt"
	"regexp"
	"strings"
	"testing"
	"time"
	"unsafe"

	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
)

type imageDetachMessageOwner struct {
	events []string
}

// contract: images.reload.captures-old-image-owner
func TestReloadSurfaceImagesRetainsOldDetachTargetThroughGenerationAdvance(t *testing.T) {
	surfaces := sidecarSessionSurfaces(t)
	c := surfaces.sidecars
	c.stopped = false
	service := &sidecar{name: "fixture-sidecar", persistent: true, outbox: make(chan queuedLine, 4),
		closeWaiters: map[string]chan error{}, retained: map[string]int{}, surfaces: map[string]bool{}}
	c.running["fixture-sidecar"] = service
	surfaces.images = NewImages()
	key := ImageKey{Surface: "surface-a", Name: "view"}
	if err := surfaces.images.Reserve(key, &ImageOwner{SidecarName: "fixture-sidecar", SidecarOwner: surfaces}); err != nil {
		t.Fatalf("reserve image: %v", err)
	}
	if !surfaces.images.Set(key, unsafe.Pointer(new(byte))) {
		t.Fatal("set image handle failed")
	}
	surfaces.images.mu.Lock()
	oldGeneration := surfaces.images.generations[key.Surface]
	surfaces.images.mu.Unlock()
	closed := false
	targets := surfaces.reloadSurfaceImages(key.Surface, func(unsafe.Pointer) { closed = true })
	if !closed {
		t.Fatal("native image region was not closed before the detach request")
	}
	if len(targets) != 1 || targets[0].Owner != surfaces || targets[0].Sidecar != "fixture-sidecar" || targets[0].Generation != oldGeneration {
		t.Fatalf("reload detach targets %+v, want the exact owner and pre-reload generation %d", targets, oldGeneration)
	}
	surfaces.images.mu.Lock()
	newGeneration := surfaces.images.generations[key.Surface]
	surfaces.images.mu.Unlock()
	if newGeneration <= oldGeneration {
		t.Fatalf("surface generation after native close: %d, want newer than %d", newGeneration, oldGeneration)
	}

	surfaces.imageDetachPageReady()
	ends := recordImageDetachEnds(surfaces)
	if err := surfaces.beginImageDetaches(targets); err != nil {
		t.Fatalf("begin image detach: %v", err)
	}
	line := <-service.outbox
	var sent sidecarRequest
	if err := json.Unmarshal(line.bytes, &sent); err != nil {
		t.Fatalf("decode detach request: %v", err)
	}
	var body struct {
		Image struct {
			Detach imageDetachAck `json:"detach"`
		} `json:"image"`
	}
	if err := json.Unmarshal(sent.Body, &body); err != nil {
		t.Fatalf("decode detach body: %v", err)
	}
	if sent.Surface != key.Surface || body.Image.Detach.Name != key.Name || body.Image.Detach.Generation != oldGeneration {
		t.Fatalf("detach request %s, want the closed image's old identity", sent.Body)
	}
	ack, _ := json.Marshal(map[string]any{"image": map[string]any{"detached": map[string]any{
		"request": body.Image.Detach.Request, "name": key.Name, "generation": oldGeneration,
		"ok": true, "result": "detached",
	}}})
	if !c.tryHandleImageEnvelope(surfaces, "fixture-sidecar", key.Surface, ReadMessageBody(ack)) {
		t.Fatal("host did not consume the supplier acknowledgement")
	}
	<-ends
}

// sentImageDetachRequest reads the detach request that the supplier service received and returns its request id.
func sentImageDetachRequest(t *testing.T, service *sidecar) string {
	t.Helper()
	line := <-service.outbox
	var sent sidecarRequest
	if err := json.Unmarshal(line.bytes, &sent); err != nil {
		t.Fatalf("decode detach request: %v", err)
	}
	var body struct {
		Image struct {
			Detach imageDetachAck `json:"detach"`
		} `json:"image"`
	}
	if err := json.Unmarshal(sent.Body, &body); err != nil {
		t.Fatalf("decode detach body: %v", err)
	}
	return body.Image.Detach.Request
}

// acknowledgeImageDetach sends the supplier acknowledgement fields of request for target.
func acknowledgeImageDetach(t *testing.T, c *Sidecars, owner SidecarOwner, target imageDetachTarget, request string, fields map[string]any) {
	t.Helper()
	detached := map[string]any{"request": request, "name": target.Name, "generation": target.Generation}
	for name, value := range fields {
		detached[name] = value
	}
	ack, err := json.Marshal(map[string]any{"image": map[string]any{"detached": detached}})
	if err != nil {
		t.Fatalf("encode detach acknowledgement: %v", err)
	}
	if !c.tryHandleImageEnvelope(owner, target.Sidecar, target.Surface, ReadMessageBody(ack)) {
		t.Fatal("host did not consume the supplier acknowledgement")
	}
}

// recordImageDetachEnds records the image-detach-ended events of the window on a channel.
func recordImageDetachEnds(surfaces *Surfaces) <-chan any {
	ends := make(chan any, 8)
	surfaces.events = func(name string, data any) {
		if name == "image-detach-ended" {
			ends <- data
		}
	}
	return ends
}

// endedEvent is the image-detach-ended data of surface with error, which is nil for a surface whose detaches all succeeded.
func endedEvent(surface string, failure any) string {
	return fmt.Sprint(map[string]any{"surface": surface, "error": failure})
}

// pendingImageDetachOf returns the pending detach of an image.
func pendingImageDetachOf(t *testing.T, surfaces *Surfaces, target imageDetachTarget) *pendingImageDetach {
	t.Helper()
	surfaces.imageDetachMu.Lock()
	defer surfaces.imageDetachMu.Unlock()
	entry := surfaces.imageDetaches[imageDetachKey{Sidecar: target.Sidecar, Surface: target.Surface, Name: target.Name}]
	if entry == nil {
		t.Fatalf("image %s of surface %s has no pending detach", target.Name, target.Surface)
	}
	return entry
}

// waitClosed waits for a channel that the waiter of a pending detach closes.
func waitClosed(t *testing.T, done <-chan struct{}, what string) {
	t.Helper()
	<-done
}

func imageDetachFixture(t *testing.T, names ...string) (*Surfaces, map[string]*sidecar) {
	t.Helper()
	surfaces := sidecarSessionSurfaces(t)
	c := surfaces.sidecars
	c.stopped = false
	services := map[string]*sidecar{}
	for _, name := range names {
		if _, declared := c.declared[name]; !declared {
			c.declared[name] = "build/" + name
			c.persistent[name] = true
		}
		service := &sidecar{name: name, persistent: true, outbox: make(chan queuedLine, 8),
			closeWaiters: map[string]chan error{}, retained: map[string]int{}, surfaces: map[string]bool{}}
		c.running[name] = service
		services[name] = service
	}
	surfaces.imageDetachPageReady()
	return surfaces, services
}

// A supplier that does not answer sends no event, so the detach waits for its acknowledgement, the end of the supplier
// connection or the end of the surface session, with no limit and no record. The supplier received the detach request, the
// event at which the test checks that the detach is pending without an end or a record; the acknowledgement then ends it.
// The request identifier is image-detach- and 26 characters of the base32 alphabet from the random source of the system.
// contract: images.detach.ends-by-its-events, images.request-identifiers-are-random-text
func TestAnImageDetachHasNoLimitAndWritesNoRecordWhileItWaits(t *testing.T) {
	isolateTraceRecords(t)
	surfaces, services := imageDetachFixture(t, "fixture-sidecar")
	c := surfaces.sidecars
	ends := recordImageDetachEnds(surfaces)
	target := imageDetachTarget{Surface: "surface-a", Name: "view", Sidecar: "fixture-sidecar", Generation: 7, Owner: surfaces}
	if err := surfaces.beginImageDetaches([]imageDetachTarget{target}); err != nil {
		t.Fatalf("begin image detach: %v", err)
	}
	request := sentImageDetachRequest(t, services["fixture-sidecar"])
	if !regexp.MustCompile(`^image-detach-[A-Z2-7]{26}$`).MatchString(request) {
		t.Fatalf("detach request identifier %q, want image-detach- and 26 characters of the base32 alphabet", request)
	}
	select {
	case data := <-ends:
		t.Fatalf("a detach without its acknowledgement ended: %v", data)
	default:
	}
	if err := surfaces.pendingImageDetachError("surface-a"); err == nil {
		t.Fatal("the surface stopped waiting for its detach")
	}
	if errors := bufferedTraces(t, "host.record.error"); len(errors) != 0 {
		t.Fatalf("error records %v, want none while the detach waits", errors)
	}
	if err := surfaces.beginImageDetaches([]imageDetachTarget{target}); err != nil {
		t.Fatalf("begin image detach on the next page start: %v", err)
	}
	select {
	case line := <-services["fixture-sidecar"].outbox:
		t.Fatalf("a page start sent a second detach for a pending image: %s", line.bytes)
	default:
	}
	acknowledgeImageDetach(t, c, surfaces, target, request, map[string]any{"ok": true, "result": "detached"})
	data := <-ends
	if fmt.Sprint(data) != endedEvent("surface-a", nil) {
		t.Fatalf("ended event data %v, want surface-a without error", data)
	}
	if errors := bufferedTraces(t, "host.record.error"); len(errors) != 0 {
		t.Fatalf("error records %v, want none after the acknowledgement", errors)
	}
}

// contract: images.detach.surface-ends-after-its-last-detach
func TestASurfaceEndsItsDetachesOnlyAfterTheAcknowledgementOfEachOfItsImages(t *testing.T) {
	surfaces, services := imageDetachFixture(t, "fixture-sidecar", "other-sidecar")
	c := surfaces.sidecars
	ends := recordImageDetachEnds(surfaces)
	targets := []imageDetachTarget{
		{Surface: "surface-a", Name: "view-a", Sidecar: "fixture-sidecar", Generation: 7, Owner: surfaces},
		{Surface: "surface-a", Name: "view-b", Sidecar: "other-sidecar", Generation: 8, Owner: surfaces},
	}
	if err := surfaces.beginImageDetaches(targets); err != nil {
		t.Fatalf("begin image detaches: %v", err)
	}
	first := sentImageDetachRequest(t, services["fixture-sidecar"])
	second := sentImageDetachRequest(t, services["other-sidecar"])
	firstEntry := pendingImageDetachOf(t, surfaces, targets[0])
	acknowledgeImageDetach(t, c, surfaces, targets[0], first, map[string]any{"ok": true, "result": "detached"})
	waitClosed(t, firstEntry.ended, "the end of the first detach")
	if err := surfaces.pendingImageDetachError("surface-a"); err == nil || !strings.Contains(err.Error(), "image view-b") {
		t.Fatalf("pending detach of surface-a after the first acknowledgement: %v, want image view-b", err)
	}
	select {
	case data := <-ends:
		t.Fatalf("the surface sent an ended event with one of two detaches pending: %v", data)
	default:
	}
	acknowledgeImageDetach(t, c, surfaces, targets[1], second, map[string]any{"ok": true, "result": "alreadyAbsent"})
	<-ends
	if err := surfaces.pendingImageDetachError("surface-a"); err != nil {
		t.Fatalf("pending detach after both acknowledgements: %v", err)
	}
}

// contract: images.detach.refusal-ends-pending
func TestARejectedImageDetachEndsThePendingDetachWithItsErrorInTheEndedEvent(t *testing.T) {
	isolateTraceRecords(t)
	surfaces, services := imageDetachFixture(t, "fixture-sidecar")
	c := surfaces.sidecars
	ends := recordImageDetachEnds(surfaces)
	target := imageDetachTarget{Surface: "surface-a", Name: "view", Sidecar: "fixture-sidecar", Generation: 7, Owner: surfaces}
	if err := surfaces.beginImageDetaches([]imageDetachTarget{target}); err != nil {
		t.Fatalf("begin image detach: %v", err)
	}
	request := sentImageDetachRequest(t, services["fixture-sidecar"])
	entry := pendingImageDetachOf(t, surfaces, target)
	acknowledgeImageDetach(t, c, surfaces, target, request, map[string]any{"ok": false, "error": "staleGeneration", "currentGeneration": 8})
	waitClosed(t, entry.ended, "the end of the rejected detach")
	if err := surfaces.pendingImageDetachError("surface-a"); err != nil {
		t.Fatalf("pending detach after the rejection: %v", err)
	}
	want := fmt.Sprintf("image detach sidecar fixture-sidecar surface surface-a image view generation 7 request %s rejected: staleGeneration (current generation 8)", request)
	select {
	case data := <-ends:
		if fmt.Sprint(data) != endedEvent("surface-a", want) {
			t.Fatalf("ended event data %v, want the rejection %q", data, want)
		}
	default:
		t.Fatal("a rejected detach sent no ended event")
	}
	// The page shows the rejection through its error display, which writes its one record.
	if errors := bufferedTraces(t, "host.record.error"); len(errors) != 0 {
		t.Fatalf("error records %v, want none from the host", errors)
	}
}

// contract: images.detach.refusal-ends-pending
func TestTheEndedEventOfASurfaceCarriesEachRejectionInImageNameOrder(t *testing.T) {
	surfaces, services := imageDetachFixture(t, "fixture-sidecar")
	c := surfaces.sidecars
	ends := recordImageDetachEnds(surfaces)
	targets := []imageDetachTarget{
		{Surface: "surface-a", Name: "view-b", Sidecar: "fixture-sidecar", Generation: 7, Owner: surfaces},
		{Surface: "surface-a", Name: "view-a", Sidecar: "fixture-sidecar", Generation: 7, Owner: surfaces},
	}
	if err := surfaces.beginImageDetaches(targets); err != nil {
		t.Fatalf("begin image detaches: %v", err)
	}
	requests := []string{sentImageDetachRequest(t, services["fixture-sidecar"]), sentImageDetachRequest(t, services["fixture-sidecar"])}
	for index, target := range targets {
		acknowledgeImageDetach(t, c, surfaces, target, requests[index], map[string]any{"ok": false, "error": "imageNameMismatch"})
	}
	want := fmt.Sprintf("image detach sidecar fixture-sidecar surface surface-a image view-a generation 7 request %s rejected: imageNameMismatch; "+
		"image detach sidecar fixture-sidecar surface surface-a image view-b generation 7 request %s rejected: imageNameMismatch", requests[1], requests[0])
	data := <-ends
	if fmt.Sprint(data) != endedEvent("surface-a", want) {
		t.Fatalf("ended event data %v, want both rejections %q", data, want)
	}
}

// contract: images.detach.session-end-releases
func TestTheEndOfTheSupplierOrTheSurfaceSessionEndsThePendingDetach(t *testing.T) {
	surfaces, services := imageDetachFixture(t, "fixture-sidecar")
	c := surfaces.sidecars
	ends := recordImageDetachEnds(surfaces)
	supplier := imageDetachTarget{Surface: "surface-a", Name: "view", Sidecar: "fixture-sidecar", Generation: 7, Owner: surfaces}
	session := imageDetachTarget{Surface: "surface-b", Name: "view", Sidecar: "fixture-sidecar", Generation: 3, Owner: surfaces}
	if err := surfaces.beginImageDetaches([]imageDetachTarget{supplier, session}); err != nil {
		t.Fatalf("begin image detaches: %v", err)
	}
	sentImageDetachRequest(t, services["fixture-sidecar"])
	sentImageDetachRequest(t, services["fixture-sidecar"])
	supplierEntry, sessionEntry := pendingImageDetachOf(t, surfaces, supplier), pendingImageDetachOf(t, surfaces, session)
	c.owners["surface-b"] = surfaces
	c.closeSurface("surface-b")
	waitClosed(t, sessionEntry.ended, "the end of the detach of surface-b")
	if err := surfaces.pendingImageDetachError("surface-b"); err != nil {
		t.Fatalf("pending detach of surface-b after its session ended: %v", err)
	}
	if err := surfaces.pendingImageDetachError("surface-a"); err == nil {
		t.Fatal("the end of the session of surface-b ended the detach of surface-a")
	}
	select {
	case data := <-ends:
		t.Fatalf("the end of a surface session sent an ended event: %v", data)
	default:
	}
	c.failImageDetaches("fixture-sidecar")
	waitClosed(t, supplierEntry.ended, "the end of the detach of surface-a")
	if err := surfaces.pendingImageDetachError("surface-a"); err != nil {
		t.Fatalf("pending detach of surface-a after its supplier ended: %v", err)
	}
	want := fmt.Sprintf("image detach sidecar fixture-sidecar surface surface-a image view generation 7 request %s ended: the supplier connection ended", supplierEntry.id)
	select {
	case data := <-ends:
		if fmt.Sprint(data) != endedEvent("surface-a", want) {
			t.Fatalf("ended event data %v, want the supplier end %q", data, want)
		}
	default:
		t.Fatal("the end of the supplier sent no ended event")
	}
}

// contract: images.detach.ended-event-waits-for-ready
func TestAnEndedEventBeforeThePageIsReadyIsSentWhenThePageReportsReady(t *testing.T) {
	surfaces, services := imageDetachFixture(t, "fixture-sidecar")
	c := surfaces.sidecars
	ends := recordImageDetachEnds(surfaces)
	surfaces.imageDetachPageStarting()
	target := imageDetachTarget{Surface: "surface-a", Name: "view", Sidecar: "fixture-sidecar", Generation: 7, Owner: surfaces}
	if err := surfaces.beginImageDetaches([]imageDetachTarget{target}); err != nil {
		t.Fatalf("begin image detach: %v", err)
	}
	request := sentImageDetachRequest(t, services["fixture-sidecar"])
	entry := pendingImageDetachOf(t, surfaces, target)
	acknowledgeImageDetach(t, c, surfaces, target, request, map[string]any{"ok": true, "result": "detached"})
	waitClosed(t, entry.ended, "the end of the detach")
	select {
	case data := <-ends:
		t.Fatalf("the ended event was sent to a page that is not ready: %v", data)
	default:
	}
	surfaces.imageDetachPageReady()
	select {
	case data := <-ends:
		if fmt.Sprint(data) != endedEvent("surface-a", nil) {
			t.Fatalf("ended event data %v, want surface-a without error", data)
		}
	default:
		t.Fatal("the ready page did not receive the ended event")
	}
}

// contract: images.detach.ended-event-waits-for-ready
func TestAPageStartRecordsTheFailuresOfTheEndsItClears(t *testing.T) {
	isolateTraceRecords(t)
	surfaces, services := imageDetachFixture(t, "fixture-sidecar")
	c := surfaces.sidecars
	ends := recordImageDetachEnds(surfaces)
	surfaces.imageDetachPageStarting()
	target := imageDetachTarget{Surface: "surface-a", Name: "view", Sidecar: "fixture-sidecar", Generation: 7, Owner: surfaces}
	if err := surfaces.beginImageDetaches([]imageDetachTarget{target}); err != nil {
		t.Fatalf("begin image detach: %v", err)
	}
	request := sentImageDetachRequest(t, services["fixture-sidecar"])
	entry := pendingImageDetachOf(t, surfaces, target)
	acknowledgeImageDetach(t, c, surfaces, target, request, map[string]any{"ok": false, "error": "imageNameMismatch"})
	waitClosed(t, entry.ended, "the end of the rejected detach")
	surfaces.imageDetachPageStarting()
	surfaces.imageDetachPageReady()
	select {
	case data := <-ends:
		t.Fatalf("a cleared end reached the next page: %v", data)
	default:
	}
	want := fmt.Sprintf("image detach sidecar fixture-sidecar surface surface-a image view generation 7 request %s rejected: imageNameMismatch", request)
	errors := bufferedTraces(t, "host.record.error")
	if len(errors) != 1 || errors[0]["where"] != "image detach" || errors[0]["text"] != want {
		t.Fatalf("error records %v, want the cleared rejection %q", errors, want)
	}
}

func (o *imageDetachMessageOwner) ProjectRoot() string { return "/fixture/root" }

func (o *imageDetachMessageOwner) Emit(name string, _ ...any) { o.events = append(o.events, name) }
func (o *imageDetachMessageOwner) DeliverSidecarMessage(SidecarMessage) {
	o.events = append(o.events, "sidecar-message")
}

// contract: images.detach.ack-consumed
func TestImageDetachAcknowledgementIsConsumedByTheHost(t *testing.T) {
	owner := &imageDetachMessageOwner{}
	target := imageDetachTarget{Surface: "surface-a", Name: "view", Sidecar: "fixture-sidecar", Generation: 7, Owner: owner}
	waiter := &imageDetachWaiter{target: target, owner: owner, result: make(chan imageDetachResult, 1)}
	sidecars := &Sidecars{imageDetachRequests: map[string]*imageDetachWaiter{"request-1": waiter}}
	body := json.RawMessage(`{"image":{"detached":{"request":"request-1","name":"view","generation":7,"ok":true,"result":"detached"}}}`)

	if !sidecars.tryHandleImageEnvelope(owner, "fixture-sidecar", "surface-a", ReadMessageBody(body)) {
		t.Fatal("image.detached was not consumed by the host")
	}
	if len(owner.events) != 0 {
		t.Fatalf("host events %v, want no page event for an internal detach acknowledgement", owner.events)
	}
	if result := <-waiter.result; !result.ok || result.result != "detached" {
		t.Fatalf("detach result %+v, want detached success", result)
	}
}

// contract: images.detach.ack-consumed
func TestImageDetachAcknowledgementIgnoresAnUnrelatedDeepMember(t *testing.T) {
	deep := strings.Repeat("[", 140) + "0" + strings.Repeat("]", 140)
	cases := []string{
		`{"image":{"detached":{"request":"request-1","name":"view","generation":7,"ok":true,"result":"detached"}},"metadata":` + deep + `}`,
		`{"image":{"detached":{"request":"request-1","name":"view","generation":7,"ok":true,"result":"detached"},"metadata":` + deep + `}}`,
		`{"image":{"detached":{"request":"request-1","name":"view","generation":7,"ok":true,"result":"detached","metadata":` + deep + `}}}`,
	}

	for index, body := range cases {
		owner := &imageDetachMessageOwner{}
		target := imageDetachTarget{Surface: "surface-a", Name: "view", Sidecar: "fixture-sidecar", Generation: 7, Owner: owner}
		request := fmt.Sprintf("request-%d", index+1)
		waiter := &imageDetachWaiter{target: target, owner: owner, result: make(chan imageDetachResult, 1)}
		sidecars := &Sidecars{imageDetachRequests: map[string]*imageDetachWaiter{request: waiter}}
		body = strings.ReplaceAll(body, "request-1", request)

		if !sidecars.tryHandleImageEnvelope(owner, "fixture-sidecar", "surface-a", ReadMessageBody(json.RawMessage(body))) {
			t.Fatalf("image.detached was not consumed for deep member location %d", index)
		}
		if len(owner.events) != 0 {
			t.Fatalf("host events %v, want no page event for deep member location %d", owner.events, index)
		}
		if result := <-waiter.result; !result.ok || result.result != "detached" {
			t.Fatalf("detach result %+v, want detached success for deep member location %d", result, index)
		}
	}
}

// contract: images.detach.ack-exact-owner
func TestImageDetachWaitsForTheMatchingSupplierAcknowledgement(t *testing.T) {
	surfaces := sidecarSessionSurfaces(t)
	c := surfaces.sidecars
	c.stopped = false
	service := &sidecar{name: "fixture-sidecar", persistent: true, outbox: make(chan queuedLine, 4),
		closeWaiters: map[string]chan error{}, retained: map[string]int{}, surfaces: map[string]bool{}}
	c.running["fixture-sidecar"] = service
	target := imageDetachTarget{Surface: "surface-a", Name: "view", Sidecar: "fixture-sidecar", Generation: 7, Owner: surfaces}

	request, result, err := c.beginImageDetach(target)
	if err != nil {
		t.Fatalf("begin image detach: %v", err)
	}
	line := <-service.outbox
	var sent sidecarRequest
	if err := json.Unmarshal(line.bytes, &sent); err != nil {
		t.Fatalf("decode detach request: %v", err)
	}
	var body struct {
		Image struct {
			Detach imageDetachAck `json:"detach"`
		} `json:"image"`
	}
	if err := json.Unmarshal(sent.Body, &body); err != nil {
		t.Fatalf("decode detach body: %v", err)
	}
	if sent.Surface != target.Surface || body.Image.Detach.Request != request || body.Image.Detach.Name != target.Name || body.Image.Detach.Generation != target.Generation {
		t.Fatalf("sent detach surface/body: %q %s, want exact target and request %q", sent.Surface, sent.Body, request)
	}

	otherOwner := &imageDetachMessageOwner{}
	wrong := []struct {
		name    string
		owner   SidecarOwner
		sidecar string
		surface string
		ack     imageDetachAck
	}{
		{"owner", otherOwner, target.Sidecar, target.Surface, imageDetachAck{Request: request, Name: target.Name, Generation: target.Generation, OK: true, Result: "detached"}},
		{"supplier", surfaces, "other-sidecar", target.Surface, imageDetachAck{Request: request, Name: target.Name, Generation: target.Generation, OK: true, Result: "detached"}},
		{"surface", surfaces, target.Sidecar, "other-surface", imageDetachAck{Request: request, Name: target.Name, Generation: target.Generation, OK: true, Result: "detached"}},
		{"request", surfaces, target.Sidecar, target.Surface, imageDetachAck{Request: "other-request", Name: target.Name, Generation: target.Generation, OK: true, Result: "detached"}},
		{"name", surfaces, target.Sidecar, target.Surface, imageDetachAck{Request: request, Name: "other-image", Generation: target.Generation, OK: true, Result: "detached"}},
		{"generation", surfaces, target.Sidecar, target.Surface, imageDetachAck{Request: request, Name: target.Name, Generation: target.Generation + 1, OK: true, Result: "detached"}},
	}
	for _, tc := range wrong {
		c.handleImageDetachAck(tc.owner, tc.sidecar, tc.surface, tc.ack)
		select {
		case <-result:
			t.Fatalf("a mismatched %s settled the image detach", tc.name)
		default:
		}
	}
	c.handleImageDetachAck(surfaces, target.Sidecar, target.Surface, imageDetachAck{
		Request: request, Name: target.Name, Generation: target.Generation, OK: true, Result: "detached",
	})
	got := <-result
	if !got.ok || got.result != "detached" {
		t.Fatalf("matching acknowledgement result %+v, want detached success", got)
	}
}

// contract: images.reload.captures-old-image-owner
func TestImageDetachRequestIdentityDoesNotRestartWithTheApplication(t *testing.T) {
	requests := map[string]bool{}
	for _, surface := range []string{"surface-before-restart", "surface-after-restart"} {
		surfaces := sidecarSessionSurfaces(t)
		c := surfaces.sidecars
		c.stopped = false
		c.running["fixture-sidecar"] = &sidecar{name: "fixture-sidecar", persistent: true, outbox: make(chan queuedLine, 1), closeWaiters: map[string]chan error{}, retained: map[string]int{}, surfaces: map[string]bool{}}
		request, _, err := c.beginImageDetach(imageDetachTarget{Owner: surfaces, Sidecar: "fixture-sidecar", Surface: surface, Name: "view", Generation: 1})
		if err != nil {
			t.Fatal(err)
		}
		if requests[request] {
			t.Fatalf("application restart reused detach request %q for another surface", request)
		}
		requests[request] = true
	}
}

// A detach that its supplier does not acknowledge keeps only its own surface pending: the page start does not fail, a page
// send of that surface is refused with the pending detach, and a send of another surface passes.
// contract: images.detach.pending-surface-is-refused
func TestAnUnacknowledgedImageDetachKeepsOnlyItsSurfacePending(t *testing.T) {
	surfaces := sidecarSessionSurfaces(t)
	c := surfaces.sidecars
	c.stopped = false
	service := &sidecar{name: "fixture-sidecar", persistent: true, outbox: make(chan queuedLine, 8),
		closeWaiters: map[string]chan error{}, retained: map[string]int{}, surfaces: map[string]bool{}}
	c.running["fixture-sidecar"] = service
	target := imageDetachTarget{Surface: "surface-a", Name: "view", Sidecar: "fixture-sidecar", Generation: 7, Owner: surfaces}
	if err := surfaces.beginImageDetaches([]imageDetachTarget{target}); err != nil {
		t.Fatalf("an unacknowledged image detach failed the page start: %v", err)
	}
	<-service.outbox
	err := surfaces.windowSidecarSend(context.Background(), "fixture-sidecar", "surface-a", json.RawMessage(`{"open":{}}`), nil)
	if err == nil || !strings.Contains(err.Error(), "image detach sidecar fixture-sidecar surface surface-a image view generation 7") ||
		!strings.HasSuffix(err.Error(), "is pending") {
		t.Fatalf("send of the pending surface returned %v, want the pending detach", err)
	}
	if err := surfaces.windowSidecarSend(context.Background(), "fixture-sidecar", "surface-b", json.RawMessage(`{"open":{}}`), nil); err != nil {
		t.Fatalf("send of another surface: %v", err)
	}
	useStepFramework(t)
	err = surfaces.attachCheckedImage(ImageKey{Surface: "surface-a", Name: "view"}, ImageRequest{Surface: "surface-a", Name: "view", Sidecar: "fixture-sidecar"})
	if err == nil || !strings.HasPrefix(err.Error(), "image detach sidecar fixture-sidecar surface surface-a image view generation 7") ||
		!strings.HasSuffix(err.Error(), "is pending") {
		t.Fatalf("image attach of the pending surface returned %v, want the pending detach", err)
	}
}

// attachSurfaces returns the surfaces of a real window whose real surface surface-a declares the image region view of fixture-sidecar, and
// the probe of the window. A task that the test queues with queueOnMainThread runs ahead of the main-thread step of the next attach.
func attachSurfaces(t *testing.T) (*Surfaces, *viewProbe) {
	t.Helper()
	p := newViewProbe(t, Theme{})
	surfaces := sidecarSessionSurfaces(t)
	surfaces.sidecars.stopped = false
	surfaces.sidecars.running["fixture-sidecar"] = &sidecar{name: "fixture-sidecar", persistent: true, outbox: make(chan queuedLine, 16),
		closeWaiters: map[string]chan error{}, retained: map[string]int{}, surfaces: map[string]bool{}}
	surfaces.images = NewImages()
	surfaces.window = &openFrontend{native: p.window}
	surfaces.views = map[string]*nativeWebview{"surface-a": {handle: p.surface}}
	surfaces.compositions = map[string]SurfaceComposition{"surface-a": {Kind: "view", Regions: []SurfaceRegion{
		{Name: "view", Kind: "image", Sidecar: "fixture-sidecar", Present: "copy"},
	}}}
	t.Cleanup(func() { runOnMainThread(func() { surfaces.closeSurfaceImages("surface-a") }) })
	return surfaces, p
}

// contract: images.lease.failed-release-is-reported
// The region is a real lease region of a real window, and a real frame is presented into it: the close of the region ends the lease, and the
// native layer runs the release callback with the identity of the frame.
func TestAReleaseThatFailsInAnOpenWindowReportsTheFailure(t *testing.T) {
	isolateTraceRecords(t)
	surfaces, _ := attachSurfaces(t)
	surfaces.compositions["surface-a"] = SurfaceComposition{Kind: "view", Regions: []SurfaceRegion{
		{Name: "view", Kind: "image", Sidecar: "fixture-sidecar", Present: "lease"},
	}}
	key := ImageKey{Surface: "surface-a", Name: "view"}
	request := ImageRequest{Surface: "surface-a", Name: "view", Sidecar: "fixture-sidecar"}
	if err := surfaces.attachCheckedImage(key, request); err != nil {
		t.Fatalf("the lease region was not created: %v", err)
	}
	region, err := surfaces.images.Get(key)
	if err != nil {
		t.Fatal(err)
	}
	runOnMainThread(func() { system.PlaceImage(region, 0, 0, 0, 0, true) })
	testplatform.PresentLeaseFrame(t, runOnMainThread, region, 1, 2, 3)
	surfaces.sidecars.mu.Lock()
	surfaces.sidecars.stopped = true
	surfaces.sidecars.mu.Unlock()
	runOnMainThread(func() { surfaces.closeSurfaceImages("surface-a") })
	for _, record := range awaitTraces(t, "host.record.error", 1) {
		if record["where"] == "image view released" && record["text"] == "sidecars are stopped" {
			return
		}
	}
	t.Fatalf("the failed release of an open window recorded no error: %v", bufferedTraces(t, "host.record.error"))
}

// contract: images.attach.one-main-step
func TestAReloadDuringAnAttachLeavesNoRegionWithoutAName(t *testing.T) {
	surfaces, p := attachSurfaces(t)
	key, request := ImageKey{Surface: "surface-a", Name: "view"}, ImageRequest{Surface: "surface-a", Name: "view", Sidecar: "fixture-sidecar"}
	// The reload of the surface and the attach of its new page, which run on the main thread ahead of the main-thread work of the attach.
	var attachedAgain error
	reloaded := queueOnMainThread(func() {
		surfaces.reloadSurfaceImages("surface-a", system.CloseImage)
		attachedAgain = surfaces.attachImageOnMain(key, request)
	})
	if err := surfaces.attachCheckedImage(key, request); err == nil {
		t.Fatal("the attach of the earlier page took the name of the new page")
	}
	<-reloaded
	if attachedAgain != nil {
		t.Fatalf("the attach of the new page: %v", attachedAgain)
	}
	if _, err := surfaces.images.Get(key); err != nil {
		t.Fatalf("the region of the new page: %v", err)
	}
	if regions := regionsOfSurface(t, p); regions != 1 {
		t.Fatalf("the surface holds %d image regions, want the one of the new page: a region has no name and stays open", regions)
	}
}

// contract: images.attach.one-main-step
func TestASurfaceCloseDuringAnAttachFindsNoNameOfTheAttach(t *testing.T) {
	surfaces, p := attachSurfaces(t)
	key, request := ImageKey{Surface: "surface-a", Name: "view"}, ImageRequest{Surface: "surface-a", Name: "view", Sidecar: "fixture-sidecar"}
	closed := queueOnMainThread(func() {
		surfaces.images.CloseSurface("surface-a", system.CloseImage)
		surfaces.images.EndGeneration("surface-a")
		delete(surfaces.views, "surface-a")
		delete(surfaces.compositions, "surface-a")
	})
	if err := surfaces.attachCheckedImage(key, request); err == nil {
		t.Fatal("the attach of a closed surface succeeded")
	}
	<-closed
	if regions := regionsOfSurface(t, p); regions != 0 {
		t.Fatalf("the attach created %d regions in a closed surface", regions)
	}
	if err := surfaces.images.Reserve(key, &ImageOwner{SidecarName: "fixture-sidecar", SidecarOwner: surfaces}); err != nil {
		t.Fatalf("the attach kept a name after the close: %v", err)
	}
}

// A malformed acknowledgement is refused with an error that names its member, the same text as the Tauri host, and the
// pending detach keeps waiting for a valid one (docs/spec/sidecars.md).
// contract: images.detach.malformed-ack-names-its-member
func TestAMalformedImageDetachAcknowledgementNamesItsMember(t *testing.T) {
	cases := []struct {
		name     string
		detached string
		want     string
	}{
		{"detached that is not an object", `5`, "image detach acknowledgement has no object payload"},
		{"missing request", `{"name":"view","generation":7,"ok":true,"result":"detached"}`, "image detach acknowledgement has no request id"},
		{"empty request", `{"request":"","name":"view","generation":7,"ok":true,"result":"detached"}`, "image detach acknowledgement has no request id"},
		{"request that is not a string", `{"request":5,"name":"view","generation":7,"ok":true,"result":"detached"}`, "image detach acknowledgement has no request id"},
		{"missing name", `{"request":"REQ","generation":7,"ok":true,"result":"detached"}`, "image detach acknowledgement REQ has no image name"},
		{"zero generation", `{"request":"REQ","name":"view","generation":0,"ok":true,"result":"detached"}`, "image detach acknowledgement REQ has no valid generation"},
		{"generation that is not a number", `{"request":"REQ","name":"view","generation":"7","ok":true,"result":"detached"}`, "image detach acknowledgement REQ has no valid generation"},
		{"missing ok", `{"request":"REQ","name":"view","generation":7,"result":"detached"}`, "image detach acknowledgement REQ has no boolean result"},
		{"ok that is not a boolean", `{"request":"REQ","name":"view","generation":7,"ok":"true","result":"detached"}`, "image detach acknowledgement REQ has no boolean result"},
		{"result that is not a string", `{"request":"REQ","name":"view","generation":7,"ok":true,"result":5}`, "image detach acknowledgement REQ has no string result"},
		{"error that is not a string", `{"request":"REQ","name":"view","generation":7,"ok":false,"error":5}`, "image detach acknowledgement REQ has no string error"},
		{"current generation that is not a number", `{"request":"REQ","name":"view","generation":7,"ok":false,"error":"staleGeneration","currentGeneration":"8"}`, "image detach acknowledgement REQ has no valid current generation"},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			isolateTraceRecords(t)
			surfaces, services := imageDetachFixture(t, "fixture-sidecar")
			c := surfaces.sidecars
			target := imageDetachTarget{Surface: "surface-a", Name: "view", Sidecar: "fixture-sidecar", Generation: 7, Owner: surfaces}
			if err := surfaces.beginImageDetaches([]imageDetachTarget{target}); err != nil {
				t.Fatalf("begin image detach: %v", err)
			}
			request := sentImageDetachRequest(t, services["fixture-sidecar"])
			body := `{"image":{"detached":` + strings.ReplaceAll(tc.detached, "REQ", request) + `}}`
			if !c.tryHandleImageEnvelope(surfaces, target.Sidecar, target.Surface, ReadMessageBody(json.RawMessage(body))) {
				t.Fatal("host did not consume the malformed acknowledgement")
			}
			want := strings.ReplaceAll(tc.want, "REQ", request)
			errors := bufferedTraces(t, "host.record.error")
			if len(errors) != 1 || errors[0]["where"] != "sidecar fixture-sidecar" || errors[0]["text"] != want {
				t.Fatalf("error records %v, want %q", errors, want)
			}
			if err := surfaces.pendingImageDetachError(target.Surface); err == nil {
				t.Fatal("a malformed acknowledgement ended the pending detach")
			}
		})
	}
}

// regionsOfSurface returns the number of the image region views that the native window of the probe holds.
func regionsOfSurface(t *testing.T, p *viewProbe) int {
	t.Helper()
	return int(testplatform.ImageRegions(t, runOnMainThread, p.window))
}

// shownRegionScenario builds a window whose surface holds one image region of a sidecar that is hidden while the page attaches
// and places the region. It returns the layout request that shows the surface; the caller applies it.
func shownRegionScenario(t *testing.T) (*Surfaces, *sidecar, SyncRequest, string) {
	t.Helper()
	p := realViewProbe(t, Theme{}, nullOriginStart())
	s := p.s
	// The layout of the test runs its steps on the thread of the test, as the layout tests do (nestedMainFramework).
	savedFramework := framework
	framework = nestedMainFramework{}
	t.Cleanup(func() { framework = savedFramework })
	const surface, sidecarName = "probe-surface", "fixture-sidecar"
	c := sidecarSessionSurfaces(t).sidecars
	c.stopped = false
	service := &sidecar{name: sidecarName, persistent: true, outbox: make(chan queuedLine, 16),
		closeWaiters: map[string]chan error{}, retained: map[string]int{}, surfaces: map[string]bool{}}
	c.running[sidecarName] = service
	s.sidecars = c
	s.images = NewImages()
	s.window = &openFrontend{native: p.window}
	s.events = func(string, any) {}
	// The first commit of the page emits page-ready, which the window of this fixture does not deliver.
	s.first.Do(func() {})
	composition := SurfaceComposition{Kind: "view", Page: "ui/page.html", Regions: []SurfaceRegion{
		{Name: "view", Kind: "image", Input: "dom", Sidecar: sidecarName, Present: "copy"},
	}}
	s.compositions = map[string]SurfaceComposition{surface: composition}
	s.surfacePlugins = map[string]string{surface: "probe"}
	s.surfacePrograms = map[string]map[string]programDeclaration{}
	// The region is attached while the surface is hidden, so its first drawing state says that it does not draw.
	s.images.SetSurfaceVisible(surface, false)
	key, request := ImageKey{Surface: surface, Name: "view"}, ImageRequest{Surface: surface, Name: "view", Sidecar: sidecarName}
	if err := s.attachCheckedImage(key, request); err != nil {
		t.Fatalf("attach the region of the hidden surface: %v", err)
	}
	// The page places the region while the surface is hidden (composition.go, placeComposition), which marks the region visible.
	if err := s.images.SetVisible(key, true); err != nil {
		t.Fatalf("place the region: %v", err)
	}
	// The window of the scenario is on the screen: a test window that is not on the screen draws no region.
	s.images.SetOnScreen(true)
	for len(service.outbox) > 0 {
		<-service.outbox
	}
	req := SyncRequest{Settled: true, Titlebar: 40, Surfaces: []Surface{
		{ID: surface, Layer: 10, Visible: true, Plugin: "probe", Rect: Rect{W: 500, H: 400}, Composition: composition,
			Start: &ViewStart{Origin: json.RawMessage(`{"directory":null}`), Diagnostics: json.RawMessage(`null`), Section: json.RawMessage(`null`), Dialog: json.RawMessage(`null`), Process: "plugin"}},
	}}
	return s, service, req, surface
}

// applyShownLayout applies the layout that shows the surface on the main thread, as the layout callback does.
func applyShownLayout(t *testing.T, s *Surfaces, req SyncRequest) {
	t.Helper()
	var applyErr error
	runOnMainThread(func() { _, _, applyErr = s.apply(s.window, req) })
	if applyErr != nil {
		t.Fatalf("show the surface: %v", applyErr)
	}
}

// awaitDrawingThatDraws reads the outbox of the sidecar until it receives the drawing state of the region named view that draws.
// It reports false when no such state arrives within five seconds.
func awaitDrawingThatDraws(service *sidecar) bool {
	limit := time.After(5 * time.Second)
	for {
		select {
		case line := <-service.outbox:
			var message struct {
				Body struct {
					Image struct {
						Drawing *ImageDrawing `json:"drawing"`
					} `json:"image"`
				} `json:"body"`
			}
			if json.Unmarshal(line.bytes, &message) == nil && message.Body.Image.Drawing != nil && message.Body.Image.Drawing.Name == "view" && message.Body.Image.Drawing.Drawing {
				return true
			}
		case <-limit:
			return false
		}
	}
}

// A hidden tab whose view restarts while it is hidden begins a new generation of its surface, and the layout that selects the tab shows
// the surface. The region of the restarted supplier must receive the drawing state of the selected tab without input.
// contract: images.drawing.shown-surface
func TestAHiddenTabSelectedAfterARestartSendsItsDrawingState(t *testing.T) {
	s, service, req, surface := shownRegionScenario(t)
	// The restart happens while the tab is hidden: the document of the view begins a generation (documents.go surfaceCommitted).
	runOnMainThread(func() { s.images.BeginGeneration(surface) })
	for len(service.outbox) > 0 {
		<-service.outbox
	}
	applyShownLayout(t, s, req)
	if !awaitDrawingThatDraws(service) {
		t.Fatal("selecting the hidden tab after its restart sent its region no drawing state that draws")
	}
}

// contract: images.drawing.shown-surface
// A region that its page attached while its surface was hidden receives the drawing state of the surface when a layout shows the surface,
// without a window change, so its supplier starts to draw (docs/spec/native-surfaces.md#image-regions).
func TestAShownSurfaceSendsTheDrawingStateOfItsRegion(t *testing.T) {
	s, service, req, _ := shownRegionScenario(t)
	applyShownLayout(t, s, req)
	if !awaitDrawingThatDraws(service) {
		t.Fatal("showing the surface sent its region no drawing state that draws: the supplier draws nothing until a window change")
	}
}

// A page that failed to mount holds no document of its surface. When the page mounts, its document begins a new generation of the surface
// (documents.go surfaceCommitted), and the core.plugins.apply that follows keeps the surface shown, so the layout changes no visibility.
// The region of the new supplier must still receive the drawing state of the shown surface, without a window change or a click.
// contract: images.drawing.shown-surface
func TestAMountedPageOfAShownSurfaceSendsTheDrawingStateAfterApply(t *testing.T) {
	s, service, req, surface := shownRegionScenario(t)
	applyShownLayout(t, s, req)
	if !awaitDrawingThatDraws(service) {
		t.Fatal("showing the surface sent its region no drawing state that draws")
	}
	for len(service.outbox) > 0 {
		<-service.outbox
	}
	// The mounted page opens its document: the surface begins a generation, as surfaceCommitted does on the main thread.
	runOnMainThread(func() { s.images.BeginGeneration(surface) })
	applyShownLayout(t, s, req)
	if !awaitDrawingThatDraws(service) {
		t.Fatal("after the page mounted and the apply ran, the shown surface sent its region no drawing state that draws: the supplier draws nothing until a window change")
	}
}
