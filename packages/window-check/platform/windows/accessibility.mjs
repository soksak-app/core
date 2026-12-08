// The accessibility elements of the windows of a process on Windows for accessibility.mjs: the elements of UI Automation, read
// through its COM interface with koffi. Each visible top-level window of the process is an element (IUIAutomation::ElementFromHandle),
// and FindAll with the scope of its subtree and the true condition gives the element of the window and every element in it, as the
// window and its entire contents of macOS; the role of an element is the name of its control type, such as Button. UI Automation
// needs no permission. accessibility.mjs loads this module on Windows.
import koffi from "koffi";

const ole32 = koffi.load("ole32.dll");
const user32 = koffi.load("user32.dll");
const CoInitializeEx = ole32.func("int32_t __stdcall CoInitializeEx(void *reserved, uint32_t model)");
const CoCreateInstance = ole32.func("int32_t __stdcall CoCreateInstance(const uint8_t *clsid, void *outer, uint32_t context, const uint8_t *iid, _Out_ void **object)");
const GetTopWindow = user32.func("intptr_t __stdcall GetTopWindow(intptr_t window)");
const GetWindow = user32.func("intptr_t __stdcall GetWindow(intptr_t window, uint32_t command)");
const IsWindowVisible = user32.func("int __stdcall IsWindowVisible(intptr_t window)");
const GetWindowThreadProcessId = user32.func("uint32_t __stdcall GetWindowThreadProcessId(intptr_t window, _Out_ uint32_t *pid)");

// The methods of the interfaces by their place in the virtual table (UIAutomationClient.h).
const Release = koffi.proto("uint32_t __stdcall Release(void *self)");
const ElementFromHandle = koffi.proto("int32_t __stdcall ElementFromHandle(void *self, intptr_t window, _Out_ void **element)");
const CreateTrueCondition = koffi.proto("int32_t __stdcall CreateTrueCondition(void *self, _Out_ void **condition)");
const FindAll = koffi.proto("int32_t __stdcall FindAll(void *self, int scope, void *condition, _Out_ void **found)");
const GetLength = koffi.proto("int32_t __stdcall get_Length(void *self, _Out_ int *length)");
const GetElement = koffi.proto("int32_t __stdcall GetElement(void *self, int index, _Out_ void **element)");
const GetControlType = koffi.proto("int32_t __stdcall get_CurrentControlType(void *self, _Out_ int *type)");
const METHODS = { Release: 2, ElementFromHandle: 6, CreateTrueCondition: 21, FindAll: 6, GetLength: 3, GetElement: 4, GetControlType: 21 };

/** The GUID text `text` as its 16 bytes. */
function guid(text) {
  const hex = text.replaceAll("-", "");
  const bytes = Buffer.alloc(16);
  bytes.writeUInt32LE(Number.parseInt(hex.slice(0, 8), 16), 0);
  bytes.writeUInt16LE(Number.parseInt(hex.slice(8, 12), 16), 4);
  bytes.writeUInt16LE(Number.parseInt(hex.slice(12, 16), 16), 6);
  Buffer.from(hex.slice(16), "hex").copy(bytes, 8);
  return bytes;
}

const CLSID_CUIAutomation = guid("ff48dba4-60ef-4201-aa87-54103eef594e");
const IID_IUIAutomation = guid("30cbe57d-d9d0-452a-ab13-7ac5ac4825ee");
const COINIT_MULTITHREADED = 0;
const RPC_E_CHANGED_MODE = 0x80010106 | 0;
const CLSCTX_INPROC_SERVER = 1;
const TREE_SCOPE_SUBTREE = 7;
const GW_HWNDNEXT = 2;
// The control types of UI Automation from UIA_ButtonControlTypeId, 50000, on (UIAutomationClient.h).
const CONTROL_TYPES = ["Button", "Calendar", "CheckBox", "ComboBox", "Edit", "Hyperlink", "Image", "ListItem", "List", "Menu",
  "MenuBar", "MenuItem", "ProgressBar", "RadioButton", "ScrollBar", "Slider", "Spinner", "StatusBar", "Tab", "TabItem", "Text",
  "ToolBar", "ToolTip", "Tree", "TreeItem", "Custom", "Group", "Thumb", "DataGrid", "DataItem", "Document", "SplitButton", "Window",
  "Pane", "Header", "HeaderItem", "Table", "TitleBar", "Separator", "SemanticZoom", "AppBar"];

/** Calls the method `name` of the COM object `object` with `args`. */
function method(object, name, prototype, ...args) {
  const table = koffi.decode(object, "void *");
  const entry = koffi.decode(table, METHODS[name] * koffi.sizeof("void *"), "void *");
  return koffi.call(entry, prototype, object, ...args);
}

/** Fails with the HRESULT `result` of the call `call` when it is a failure. */
function succeeded(result, call) {
  if (result < 0) throw new Error(`UI Automation ${call} failed (HRESULT 0x${(result >>> 0).toString(16)})`);
}

/** Runs `work` with the COM object that `create` gives through its out pointer, and releases the object after it. */
function holding(create, call, work) {
  const out = [null];
  succeeded(create(out), call);
  if (out[0] === null) throw new Error(`UI Automation ${call} gave no object`);
  try {
    return work(out[0]);
  } finally {
    method(out[0], "Release", Release);
  }
}

/** The visible top-level windows of the process `pid`, front to back. */
function windowsOf(pid) {
  const windows = [];
  for (let window = GetTopWindow(0); window !== 0; window = GetWindow(window, GW_HWNDNEXT)) {
    const owner = [0];
    GetWindowThreadProcessId(window, owner);
    if (owner[0] === pid && IsWindowVisible(window) !== 0) windows.push(window);
  }
  return windows;
}

/** The name of the control type `type`. */
function roleName(type) {
  return CONTROL_TYPES[type - 50000] ?? `#${type}`;
}

/** Whether this process may read the accessibility elements; UI Automation asks for no permission. */
export function trusted() {
  return true;
}

/** The number of the windows of the process `pid` and the role of each window and of each element in it: `{windows, roles}`. */
export function windowRoles({ pid }) {
  const initialized = CoInitializeEx(null, COINIT_MULTITHREADED);
  if (initialized < 0 && initialized !== RPC_E_CHANGED_MODE) succeeded(initialized, "CoInitializeEx");
  const windows = windowsOf(pid);
  const roles = [];
  holding((out) => CoCreateInstance(CLSID_CUIAutomation, null, CLSCTX_INPROC_SERVER, IID_IUIAutomation, out), "CoCreateInstance", (automation) =>
    holding((out) => method(automation, "CreateTrueCondition", CreateTrueCondition, out), "CreateTrueCondition", (condition) => {
      for (const window of windows) {
        holding((out) => method(automation, "ElementFromHandle", ElementFromHandle, window, out), "ElementFromHandle", (element) =>
          holding((out) => method(element, "FindAll", FindAll, TREE_SCOPE_SUBTREE, condition, out), "FindAll", (found) => {
            const length = [0];
            succeeded(method(found, "GetLength", GetLength, length), "get_Length");
            for (let index = 0; index < length[0]; index++) {
              holding((out) => method(found, "GetElement", GetElement, index, out), "GetElement", (item) => {
                const type = [0];
                succeeded(method(item, "GetControlType", GetControlType, type), "get_CurrentControlType");
                roles.push(roleName(type[0]));
              });
            }
          }));
      }
    }));
  return { windows: windows.length, roles };
}
