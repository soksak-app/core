// The project home: the launcher that a window shows when it has no project in front (docs/spec/projects.md#project-home). It lists the
// projects of the registry, opens one in place, pins, and removes records from the list. It has no tabs and no plugin entry.
import * as projects from "./projects.js";
import { fresh } from "./plane.js";
import { windows } from "@soksak/runtime";
import { delegate, mark, run } from "./commands.js";
import { errorToasts, hideError, showError } from "./shown-errors.js";
import * as parts from "./components-home.js";
import { controlsButtonElement } from "./components-form.js";
import { badge, letterMark, shortcutText } from "./settings-components.js";
import { dayLabel } from "./day-label.js";
import { EXPOSURE_ERRORS, ExposureError } from "@soksak/plugin-api";

const TINTS = ["#ffb36b", "#7fe3b0", "#7db4ff", "#e08bd8", "#f2d16b"];

/** The color of a new project: the first tint that no color of used names, and the first tint when every tint is used
 * (docs/spec/projects.md#project-folder). */
// default: if every color is already in use, the first color is used again.
export const projectColor = (used) => TINTS.find((tint) => !used.includes(tint)) ?? TINTS[0];

/** The color of the project that core.project.open {root, color} opens: a color of the form #rrggbb, in either letter case, which
 * every workbench draws, or the first tint when the request gives none. Any other text, the empty text too, is invalid params
 * (docs/spec/projects.md#project-folder). */
export function openColor({ color }) {
  if (color === undefined) return TINTS[0];
  if (typeof color !== "string" || !/^#[0-9a-fA-F]{6}$/.test(color)) {
    throw new ExposureError(EXPOSURE_ERRORS.invalidParams, "color must have the form #rrggbb");
  }
  return color;
}

/** The git address without its surrounding spaces and the name of its repository: the part after its last / or : once the address has
 * lost its trailing / and then its .git suffix. An empty address, an address that starts with -, which git would read as an option, and
 * an address without a name are refused (docs/spec/projects.md#project-folder). */
export function repositoryName(address) {
  const text = address.trim();
  if (text === '') throw new Error('the address is empty');
  if (text.startsWith('-')) throw new Error('the address starts with -');
  const name = text.replace(/\/+$/, '').replace(/\.git$/, '').split(/[/:]/).pop();
  if (name === '') throw new Error('the address has no repository name');
  return { address: text, name };
}

/** The folder of a clone: <destination>/<name> (docs/spec/projects.md#project-folder). */
export const cloneTarget = (destination, name) => `${destination.replace(/\/+$/, '')}/${name}`;

/** The suggested name of a new project folder in the save panel. */
const NEW_FOLDER_NAME = 'my-project';

/* Folder error messages of the host (workspace.folder.messages in docs/spec/host-contract.md) and the reason shown on the row. The row shows the path
   on its own line, so the reason does not contain the path. */
const FOLDER_REASONS = [
  ['project directory does not exist: ', '폴더가 없습니다.'],
  ['project directory is not readable: ', '폴더를 읽을 권한이 없습니다.'],
  ['not a project directory: ', '폴더가 아니라 파일입니다.'],
];

/** Converts a folder error message to the reason of the row. A message that is not in the contract is shown unchanged. */
function folderReason(message) {
  const known = FOLDER_REASONS.find(([prefix]) => message.startsWith(prefix));
  return known ? known[1] : `폴더를 확인할 수 없습니다: ${message}`;
}


/** The order of the rows: pinned projects first, then the newest last-opened time first. */
function ordered(list) {
  // default: a project that was never opened has no lastOpened, so it sorts as the oldest.
  return [...list].sort((a, b) => Number(b.pinned) - Number(a.pinned) || (b.lastOpened ?? 0) - (a.lastOpened ?? 0));
}

/**
 * The key hints of the footer of the home: each bound key in its key cap and its label after it. The keys of core.home.confirm and
 * core.settings.open are the key text of the platform, and a pair whose key is not bound is left out (docs/spec/projects.md#project-home).
 */
function homeFoot() {
  const pairs = [["↑↓", "이동"], ["Enter", "열기"], [shortcutText("core.home.confirm"), "목록에서 빼기"], [shortcutText("core.settings.open"), "설정 · 플러그인"]];
  const foot = parts.homeFootElement(document);
  for (const [key, label] of pairs) {
    if (key === null) continue;
    foot.append(parts.homeFootKeyElement(document));
    foot.lastChild.append(parts.homeFootCapElement(document, { text: key }), parts.homeFootLabelElement(document, { text: label }));
  }
  return foot;
}

/**
 * Creates the project home. The home draws into root; render redraws it from the registry, and state reads the screen.
 */
export function createHome(root) {
  const list = parts.homeListElement(document, { name: 'core.home.list', label: '프로젝트' });
  const actionsRow = parts.homeActionsElement(document);
  const brand = parts.homeBrandElement(document);
  brand.append(parts.homeLogoElement(document, { icon: 'brand-logo', label: 'soksak' }), parts.homeQuestionElement(document, { text: '어디서 시작할까?' }));
  const panel = parts.homePanelElement(document);
  panel.append(brand, parts.homeSearch(), actionsRow, list, homeFoot());
  const pad = parts.homePadElement(document);
  pad.append(panel);
  parts.homeScreenApply(root).replaceChildren(pad);
  const search = root.querySelector('[data-expose="core.home.search"]');
  // Cmd+Backspace in the search field runs the declared command of its shortcut row, core.home.confirm {answer: ask}, which asks the removal
  // of the selected row, as the design's launcher input does; the field keeps its text (docs/spec/projects.md#project-home). The event
  // stops here, so the window shortcut does not run the command again.
  search.addEventListener('keydown', (event) => {
    if (event.key !== 'Backspace' || !event.metaKey) return;
    event.preventDefault();
    event.stopPropagation();
    run('core.home.confirm', { answer: 'ask' });
  });
  const errors = errorToasts(root.ownerDocument);
  // Keeps the rows of the last render, so that a row which did not change stays in the document.
  const rows = new Map();
  let selected = null;
  // The query of the last core.home.search. The field shows a typed text before its command runs, so the field cannot tell whether
  // the command changes the query.
  let searched = '';
  let confirming = null;
  // null while the home runs no clone, and else {line}, the last output line of git that the clone sent, which is null before the
  // first line (docs/spec/projects.md#project-folder).
  let cloning = null;
  let pending = false;
  // Whether the window shows the home; the settings tab in front and a workspace hide it.
  let visible = false;

  // default: a folder that has not been read yet has no error.
  const folders = new Map();
  const checks = new Map();
  let checkCount = 0;
  let foldersFor = null;
  // The error of the stored layout that the home shows for each project root (docs/spec/projects.md#persistence).
  const layouts = new Map();

  // default: an error value without a message is shown as the value itself.
  const fail = (reason) => errors.show(String(reason.message ?? reason), '', 'home', 'home');
  async function perform(work) {
    if (pending) return;
    pending = true; errors.withdraw('home');
    root.setAttribute('aria-busy', 'true');
    try { await work(); } catch (reason) { fail(reason); }
    finally { pending = false; root.removeAttribute('aria-busy'); render(); }
  }

  /** The projects that the search matches by name and path. */
  function matching() {
    const query = search.value.trim().toLocaleLowerCase();
    return ordered(projects.all().filter((p) => `${p.title} ${p.root}`.toLocaleLowerCase().includes(query)));
  }

  /* Folder checks: each path is asked of the host when the list changes. Only the answer of the latest check of a path replaces its result. */
  function checkFolders(all) {
    const key = all.map((p) => p.root).join('\n');
    if (foldersFor === key) return;
    foldersFor = key;
    for (const path of [...folders.keys()]) if (!all.some((p) => p.root === path)) { folders.delete(path); checks.delete(path); hideError(document, `home project ${path}`); }
    for (const project of all) {
      const check = ++checkCount;
      checks.set(project.root, check);
      windows.folder(project.root).then(
        () => settleFolder(project.root, check, null),
        (reason) => settleFolder(project.root, check, String(reason.message)),
      );
    }
  }
  function settleFolder(path, check, error) {
    if (checks.get(path) !== check) return;
    folders.set(path, error);
    render();
  }

  /**
   * Shows the error of the stored layout of each project once at the place home layout <root>, in place of an earlier error of that
   * project, and hides the error of a project whose layout passes or that left the registry (docs/spec/projects.md#persistence).
   */
  function checkLayouts(all) {
    const errors = new Map();
    for (const project of all) {
      const error = projects.previewError(project);
      if (error !== null) errors.set(project.root, error);
    }
    for (const [root, error] of layouts) if (errors.get(root) !== error) hideError(document, `home layout ${root}`);
    for (const [root, error] of errors) if (layouts.get(root) !== error) showError(document, `home layout ${root}`, error);
    layouts.clear();
    for (const [root, error] of errors) layouts.set(root, error);
  }

  /** One row. The row presses open the project; its buttons run their own commands. */
  function rowNode(project, group, separated) {
    const open = projects.isOpen(project.id);
    // default: a folder without a recorded error has no error.
    const folderError = folders.get(project.root) ?? null;
    const isConfirming = confirming === project.id;
    // The row is homeRow, or homeRowConfirm while it asks its removal; a row that follows another row has the rule line on its top edge.
    const row = isConfirming ? parts.homeRowConfirmElement(document, { separated }) : parts.homeRowElement(document, { label: project.title, selected: selected === project.id, separated });
    // The row is an option of the list of the launcher, which the keys of the search select.
    row.id = `ln-${project.id}`;
    row.setAttribute("role", "option");
    row.setAttribute("aria-selected", String(selected === project.id));
    Object.assign(row.dataset, { projectId: project.id, group, selected: String(selected === project.id), open: String(open), pinned: String(Boolean(project.pinned)) });
    if (isConfirming) {
      row.dataset.confirm = "";
      const cancel = controlsButtonElement(document, { name: 'core.home.confirm', label: '취소' });
      mark(cancel, 'core.home.confirm', { project: project.id, answer: 'no' });
      const yes = controlsButtonElement(document, { name: 'core.home.confirm', label: '빼기', variant: 'danger' });
      mark(yes, 'core.home.confirm', { project: project.id, answer: 'yes' });
      const buttons = parts.homeRowConfirmButtonsElement(document);
      buttons.append(cancel, yes);
      row.append(parts.homeRowQuestionElement(document, { text: `${project.title} — 목록에서 뺄까? 폴더는 그대로 둔다.` }), buttons);
      return row;
    }
    mark(row, 'core.home.open', { project: project.id });
    // The name opens the project; the badge of an open project follows it (the shared Badge in the acc tone, which names no element: the
    // open state is the status core.projects).
    const name = parts.homeRowNameElement(document, { name: 'core.home.open', label: project.title, item: project.id, badge: open ? [badge({ text: "열림", tone: "acc", expose: null })] : [] });
    mark(name, 'core.home.open', { project: project.id });
    const main = parts.homeRowMainElement(document);
    main.append(name, parts.homeRowPathElement(document, { name: 'core.home.row-path', text: project.root }));
    if (folderError !== null) {
      main.append(parts.homeRowMissingElement(document, { text: "폴더를 열 수 없음" }));
      showError(document, `home project ${project.root}`, folderReason(folderError));
    } else if (folders.has(project.root)) {
      hideError(document, `home project ${project.root}`);
    }
    // A stored layout that fails marks the row; checkLayouts shows its error.
    if (layouts.has(project.root)) main.append(parts.homeRowMissingElement(document, { text: "레이아웃을 열 수 없음" }));
    // default: a project that was never opened has no last-opened time, so its row shows no day.
    const day = project.lastOpened === undefined || project.lastOpened === null ? '' : dayLabel(project.lastOpened, Date.now());
    // The name and the tooltip of a row button are the project and the action (homeRowPin, homeRowRemove).
    const pin = parts.homeRowPinElement(document, {
      name: 'core.home.pin', label: `${project.title} ${project.pinned ? '고정 풀기' : '위에 고정'}`, icon: project.pinned ? 'pinOn' : 'pin', pressed: Boolean(project.pinned),
    });
    mark(pin, 'core.home.pin', { project: project.id });
    const remove = parts.homeRowRemoveElement(document, { name: 'core.home.remove-ask', label: `${project.title} 목록에서 빼기`, icon: 'row-close' });
    mark(remove, 'core.home.confirm', { project: project.id, answer: 'ask' });
    // The meta holds the space count and, for a project that was opened, the day of its last opening.
    const meta = parts.homeRowMetaElement(document);
    meta.append(parts.homeRowMetaLineElement(document, { text: `스페이스 ${project.spaces.length}` }));
    if (day !== '') meta.append(parts.homeRowMetaLineElement(document, { text: day }));
    // The buttons keep their place and show while the row is selected or pinned or under the pointer (homeRowActions).
    const actions = parts.homeRowActionsElement(document, { selected: selected === project.id, pinned: Boolean(project.pinned) });
    actions.append(pin, remove);
    row.append(letterMark({ name: project.title, id: project.id }), main, meta, actions);
    return row;
  }

  /** Draws the list: the groups, the rows, the path row or the no-result note, and the add buttons. */
  function renderList(shown) {
    const wanted = [];
    const pinned = shown.filter((p) => p.pinned);
    const others = shown.filter((p) => !p.pinned);
    const groupTitle = (text) => { wanted.push(parts.homeGroupTitleElement(document, { text })); };
    const seen = new Set();
    // A row after another row of its group is separated by the rule line; the first row of a group follows a title or nothing.
    const nodes = (items, group) => items.map((project, index) => {
      seen.add(project.id);
      // default: a row whose state did not change is kept.
      const key = JSON.stringify([project, selected === project.id, confirming === project.id, projects.isOpen(project.id), folders.get(project.root) ?? null, layouts.get(project.root) ?? null, group, index > 0]);
      const kept = rows.get(project.id);
      if (kept?.key === key) return kept.node;
      const node = rowNode(project, group, index > 0);
      rows.set(project.id, { key, node });
      return node;
    });
    // A group title shows only while a pinned project exists.
    if (pinned.length) { groupTitle('고정'); wanted.push(...nodes(pinned, 'pinned')); }
    if (pinned.length && others.length) groupTitle('최근');
    if (others.length) wanted.push(...nodes(others, 'recent'));
    for (const id of [...rows.keys()]) if (!seen.has(id)) rows.delete(id);
    const query = search.value.trim();
    if (!shown.length && query) {
      if (/^[/~]/.test(query)) {
        const open = controlsButtonElement(document, { name: 'core.home.path', label: '열기', variant: 'primary' });
        mark(open, 'core.home.open-path', { path: query });
        const row = parts.homeEntryElement(document);
        row.append(parts.homeEntryHintElement(document, { text: '이 경로를 프로젝트로 연다:' }), parts.homeEntryValueElement(document, { text: query }), open);
        wanted.push(row);
      } else if (isGitAddress(query)) {
        const clone = controlsButtonElement(document, { name: 'core.home.clone', label: 'git 저장소 가져오기', variant: 'primary' });
        mark(clone, 'core.home.clone', { address: query });
        const row = parts.homeEntryElement(document);
        row.append(parts.homeEntryValueElement(document, { text: query }), clone);
        wanted.push(row);
      } else {
        wanted.push(parts.homeNoResultsElement(document, { name: 'core.home.no-results', text: `“${query}”와 맞는 프로젝트가 없다.` }));
      }
    }
    // While a clone runs, the last output line of git follows the rows.
    if (cloning?.line) wanted.push(parts.homeCloneProgressElement(document, { name: 'core.home.clone-progress', text: cloning.line }));
    place(list, wanted);
  }

  /** Arranges the children of parent in the order of nodes. An element already in place is not moved, and a child that is not in nodes is removed. */
  function place(parent, nodes) {
    const keep = new Set(nodes);
    for (const child of [...parent.children]) if (!keep.has(child)) child.remove();
    // default: a node after the last child of the parent is inserted last.
    nodes.forEach((node, index) => { if (parent.children[index] !== node) parent.insertBefore(node, parent.children[index] ?? null); });
  }

  /** The actions row: the new project button and the open folder button. */
  function renderActions() {
    if (actionsRow.children.length) return;
    for (const [name, label, icon, primary] of [['core.home.add', '새 프로젝트', 'plus', true], ['core.home.open-folder', '폴더 열기', 'folder', false],
      ['core.home.import', 'git 저장소 가져오기', 'refresh', false]]) {
      const button = parts.homeActionButtonElement(document, { name, label, icon, primary });
      mark(button, name);
      actionsRow.append(button);
    }
  }

  /** Whether the search text is a git address: a URL with a scheme, an scp-like address, or a path that ends with .git. */
  /** A git address starts with https://, http://, ssh:// or git@, or ends with .git (docs/spec/projects.md#project-folder). */
  function isGitAddress(text) {
    return /^(https?:\/\/|ssh:\/\/|git@)|\.git$/.test(text);
  }
  /** Opens the project at root. The color is the first one that no project of the list uses. */
  function openProjectAt(root) {
    return projects.open({ root, color: projectColor(projects.all().map((p) => p.color)), layout: fresh() });
  }

  function render() {
    if (!projects.inHome()) return;
    const all = projects.all();
    checkFolders(all);
    checkLayouts(all);
    const shown = matching();
    // default: when the selected row left the list, the first row is selected.
    if (!shown.some((p) => p.id === selected)) selected = shown[0]?.id ?? null;
    // Each row carries its selection, so the rows of the selection and of the previous selection are drawn again.
    renderActions();
    renderList(shown);
  }

  const state = () => {
    const folderErrors = {};
    for (const project of projects.all()) if (folders.get(project.root)) folderErrors[project.id] = folders.get(project.root);
    return {
      query: search.value,
      selected,
      rows: matching().map((p) => p.id),
      confirming,
      previewErrors: Object.fromEntries(projects.all().flatMap((project) => {
        const error = projects.previewError(project);
        return error === null ? [] : [[project.id, error]];
      })),
      folderErrors,
      pending,
    };
  };

  const actions = {
    select(step) {
      if (step !== -1 && step !== 1) throw new Error(`step must be -1 or 1, not ${step}`);
      const ids = matching().map((p) => p.id);
      if (!ids.length) return;
      const at = ids.indexOf(selected);
      selected = ids[(at < 0 ? 0 : at + step + ids.length) % ids.length];
      render();
    },
    search(text) {
      if (typeof text !== 'string') throw new Error('query must be a string');
      search.value = text;
      // A changed query selects the first row that it shows, as the list autocomplete with automatic selection of the WAI-ARIA combobox
      // pattern selects its first suggestion; the same query keeps the selected row (docs/spec/projects.md#project-home).
      if (text !== searched) selected = null;
      searched = text;
      render();
    },
    escape() { if (search.value !== '') actions.search(''); },
    // default: opening without an id opens the selected row.
    open: (id) => { const target = id ?? selected; if (target === null) throw new Error('there is no row to open'); return perform(() => projects.activate(target)); },
    // default: without an id the selected row is the row of the answer (docs/spec/projects.md#project-home).
    confirm(id, answer) {
      if (!['ask', 'no', 'yes'].includes(answer)) throw new Error(`unknown answer ${answer}`);
      const target = id ?? selected; // default: without an id the selected row is the row of the answer, as docs/spec/projects.md states: "for the selected row".
      if (target === null) throw new Error('there is no row to confirm');
      if (answer === 'yes') return actions.remove(target);
      confirming = answer === 'ask' ? target : null;
      render();
    },
    // Removes the record and its spaces from the registry; the folder is not changed (docs/spec/projects.md#project-home).
    remove: (id) => perform(() => projects.close(id)),
    pin: (id) => { const project = projects.all().find((p) => p.id === id); if (!project) throw new Error(`unknown project ${id}`); return perform(() => projects.pin(id, !project.pinned)); },
    /** Creates a folder in the place that the save panel chooses, and opens it as a project (docs/spec/projects.md#project-home). */
    add() {
      if (!windows.createsFolders) throw new Error('this application cannot create folders');
      return perform(async () => {
        const path = await windows.saveFolder({ suggestedName: NEW_FOLDER_NAME });
        if (path === null) return;
        const cut = path.lastIndexOf('/');
        // default: a path without a folder part before its last slash is in the root folder.
        const created = await windows.createFolder({ parent: path.slice(0, cut) || '/', name: path.slice(cut + 1) });
        await openProjectAt(created.root);
      });
    },
    /** Opens the folder that the system folder dialog chooses as a project. */
    openFolder() {
      return perform(async () => {
        const path = await windows.chooseFolder();
        if (path) await openProjectAt(path);
      });
    },
    /** Focuses the search field, where the address of a repository is typed. */
    importRepository() {
      if (!windows.clonesRepositories) throw new Error('this application cannot import repositories');
      search.focus();
    },
    /** Clones the address into the folder that the system folder dialog chooses, and opens the clone as a project. */
    clone(address) {
      if (!windows.clonesRepositories) throw new Error('this application cannot import repositories');
      if (typeof address !== 'string') throw new Error('address must be a string');
      const { address: text, name } = repositoryName(address);
      return perform(async () => {
        const folder = await windows.chooseFolder();
        if (!folder) return;
        cloning = { line: null };
        let cloned;
        try {
          cloned = await windows.cloneProject({ address: text, target: cloneTarget(folder, name) }, (line) => { cloning.line = line; render(); });
        } finally {
          cloning = null;
          render();
        }
        await openProjectAt(cloned.root);
      });
    },
    /** Opens the path that the person typed as a project directly. */
    openPath(path) {
      if (typeof path !== 'string' || path.trim() === '') throw new Error('path must be a non-empty string');
      return perform(() => openProjectAt(path.trim()));
    },
  };

  // The keys of the home run declared commands; the search field keeps its own text editing keys.
  root.addEventListener('keydown', (event) => {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') { event.preventDefault(); run('core.home.select', { step: event.key === 'ArrowDown' ? 1 : -1 }); }
    else if (event.key === 'Enter' && selected !== null) { event.preventDefault(); run('core.home.open', {}); }
    else if (event.key === 'Escape' && search.value !== '') { event.preventDefault(); run('core.home.search', { query: '' }); }
  });
  delegate(root);
  /** Takes whether the window shows the home. The search field takes the focus when the home is shown (docs/spec/projects.md#project-home). */
  function shown(now) {
    if (now && !visible) search.focus();
    visible = now;
  }

  return { render, shown, state, actions, refreshFolders: () => { foldersFor = null; }, idle: () => Promise.resolve() };
}
