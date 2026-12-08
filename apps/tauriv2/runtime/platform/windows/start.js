// Start document of the main page (docs/spec/native-host.md#page-start). Created by a custom scheme handler that knows the requesting webview.
// Fetches only the main page. This request starts the page of that window. WebView2 refuses a cross-origin request of a scheme
// that is not http or https, so the page at http://tauri.localhost reaches soksak://core/start.json at the address of the custom
// protocol on Windows, http://soksak.<owner>.localhost/<path> (docs/spec/native-host.md#application-addresses).
export { default } from "http://soksak.core.localhost/start.json" with { type: "json" };
