// Start document of the main page (docs/spec/native-host.md#page-start). Created by a custom scheme handler that knows the requesting webview.
// Fetches only the main page. This request starts the page of that window. WebKitGTK fetches the soksak scheme from the page origin
// tauri://localhost at the address soksak://<owner>/<path> (docs/spec/native-host.md#application-addresses).
export { default } from "soksak://core/start.json" with { type: "json" };
