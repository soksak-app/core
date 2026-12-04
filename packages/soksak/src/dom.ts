/// <reference lib="dom" />
/**
 * DOM binding for `Soksak`.
 *
 * The view sets position, manages element lifecycle and handles pointer input.
 * Card elements come from the host's `createCard` callback; on those the view
 * writes `position`, `left`, `top`, `width`, `height` and `data-card-id`.
 *
 * It creates two kinds of element of its own. A rule has `class`, `data-axis`,
 * `data-virtual`, and `position`, `pointer-events: none`, `left`, `top`,
 * `width`, `height`. A divider has `class`, `data-axis`, `data-line`,
 * `data-dragging` while dragged, `tabindex="0"`, `role="separator"`, and
 * `position`, `touch-action: none`, `left`, `top`, `width`, `height`.
 *
 * The host element needs a non-static `position`; the view places children
 * absolutely inside it.
 */

import { measure } from './card.js';
import { Soksak } from './soksak.js';
import type { Axis, Card, Divider, Rect, Rule } from './soksak.js';

export type ChangeReason = 'drag' | 'center' | 'merge' | 'resize' | 'render';

/**
 * The boundary operations that the divider gestures run. A host whose model
 * draws the cards at other rectangles than the grid, and keeps rules of its own
 * for a line, supplies them; the default is the grid's own.
 */
export interface BoundaryModel {
  /** A drag step: as `moveBoundary(axis, line, px)` of the grid. Returns where the boundary stands. */
  move(axis: Axis, line: number, px: number): number;
  /** An arrow key: as `moveBoundary(axis, line, px)` of the grid, one step away. Returns where the boundary stands. */
  step(axis: Axis, line: number, px: number): number;
  /** The second press of a pair and Enter: as `centerBoundary(axis, line)` of the grid. Returns where the boundary stands. */
  center(axis: Axis, line: number): number;
  /**
   * The end of a drag that moved the boundary. Returns whether the end merged a line, which the operations of the grid never do: a
   * move onto another line joins the two lines as it reaches it, because the derived lines hold one coordinate once. A host that
   * stores the result of a drag through an operation of its own runs it here, from where the drag left the boundary.
   */
  end(axis: Axis, line: number): boolean;
}

export interface ViewOptions {
  /**
   * Build the element for a card. Called once per card. The element is reused
   * across renders. The view sets `position`, `left`, `top`, `width`, `height`
   * and `data-card-id` on it, and nothing else.
   */
  createCard(card: Card): HTMLElement;
  /** Called on every render for every card, after the rect is applied. */
  updateCard?(el: HTMLElement, card: Card, rect: Rect): void;
  /** Called on every render for every divider, after its rect is applied. */
  updateDivider?(el: HTMLElement, divider: Divider): void;
  /** Called when a card element is about to be removed. */
  destroyCard?(el: HTMLElement, card: Card): void;
  /** Class name stem for the elements the view creates. Default `sp`. */
  classPrefix?: string;
  /** Draw the boundary lines. Set false to draw them yourself from `grid.rules()`. Default true. */
  rules?: boolean;
  /** Fired after any interaction the view handled, and after `render()`. */
  onChange?(reason: ChangeReason): void;
  /**
   * Prepare the supplied rectangles before calling `draw`.
   * The callback receives one immutable draw request: the card rectangles and the
   * dividers with the grab areas that the draw writes, none in fullscreen. Without
   * this hook, changes draw immediately. Native presentation is the host's
   * responsibility, and a host whose views cover the cards gives the grab areas
   * the pointer over them.
   */
  commit?(rects: ReadonlyMap<string, Rect>, draw: () => void, dividers: readonly Divider[]): void;
  /** Keep the plane size in sync with the host element. Default true. */
  observeResize?: boolean;
  /**
   * How far past the plane a rule may run to reach the frame around it.
   *
   * A host that places the plane inside a frame draws that frame's border this
   * far from where a rule ends, leaving a visible break. Only the host has that
   * distance: the view receives an element, and the element's own padding does
   * not move absolutely positioned children. Default 0.
   */
  bleed?: number;
  /** The boundary operations of the divider gestures. Default: those of the grid. */
  boundary?: BoundaryModel;
  /** The drawn arrangement of a host that draws the cards elsewhere than the grid's rects. Default: that of the grid. */
  drawn?: DrawnModel;
  /**
   * The order of the card elements in the host element, every card id of the
   * grid once: the order in which the keyboard and a reader of the document
   * meet the cards. A host that arranges the cards in a structure of its own,
   * as boxes that hold several cards, gives the order of that structure.
   * Without it, the order is the reading order of the grid, by the first row
   * line and then by the first column line. The view asks it when it prepares
   * a draw, with the cards of that draw, and a held draw paints that order.
   */
  order?(cards: readonly Card[]): readonly string[];
}

/** A rule as a host draws it: `bleed` false keeps it off the frame around the plane. */
export interface DrawnRule extends Rule {
  bleed: boolean;
}

/**
 * The arrangement the view draws: the rect of each card, the rules and the
 * dividers, and the boxes it may show fullscreen. A host whose cards stand
 * elsewhere than the grid's rects, as below headers of its own, supplies its own.
 */
export interface DrawnModel {
  /** Whether the view may show `id` fullscreen: a card of the grid or a box of the host. */
  has(id: string): boolean;
  /**
   * The rect of each card to draw. With `fullscreen` only the cards shown with
   * it; every other card is hidden.
   */
  rects(fullscreen: string | null): ReadonlyMap<string, Rect>;
  /** The rules to draw while nothing is fullscreen. */
  rules(): readonly DrawnRule[];
  /** The dividers to draw while nothing is fullscreen. */
  dividers(): readonly Divider[];
}

/**
 * Extends a rule that reaches the plane's edge to the frame around it.
 *
 * Only the ends that reach the plane edge are extended. A rule ending against a
 * card is left unchanged.
 */
function reach(rule: Rule, width: number, height: number, bleed: number): Rect {
  if (bleed <= 0) return rule;
  if (rule.axis === 'x') {
    const head = rule.y <= EDGE ? bleed : 0;
    const tail = rule.y + rule.h >= height - EDGE ? bleed : 0;
    return { x: rule.x, y: rule.y - head, w: rule.w, h: rule.h + head + tail };
  }
  const head = rule.x <= EDGE ? bleed : 0;
  const tail = rule.x + rule.w >= width - EDGE ? bleed : 0;
  return { x: rule.x - head, y: rule.y, w: rule.w + head + tail, h: rule.h };
}

/** Near enough to the plane's edge to be at it. */
const EDGE = 0.5;

interface DragState {
  /** The divider that started it. Only that one may continue it. */
  on: HTMLElement;
  axis: Axis;
  line: number;
  from: number;
  base: number;
  /**
   * Where the boundary stood when the view last moved it.
   *
   * The view keeps this at every change it makes, so a paint it did not cause
   * can tell a boundary that stayed put from one the host renumbered away.
   */
  stood: number;
  moved: boolean;
}

interface PaintSnapshot {
  fullscreen: string | null;
  cards: readonly Card[];
  /** The order of the card elements that `order` gave for `cards` when the draw was prepared. */
  order: readonly string[];
  /** The cards the drawn model shows; the others are hidden while something is fullscreen. */
  shown: ReadonlySet<string>;
  rects: ReadonlyMap<string, Rect>;
  rules: readonly DrawnRule[];
  dividers: readonly Divider[];
  width: number;
  height: number;
  /**
   * One device pixel when the snapshot was taken. The commit reports the rects on
   * this grid and the paint writes them on it, so a ratio that changes between
   * the two does not move the elements off the rects the host was given; the
   * resolution listener draws again on the new grid.
   */
  step: number;
}

const DOUBLE_TAP_MS = 350;

export class SoksakView {
  private host: HTMLElement;
  private grid: Soksak;
  private options: ViewOptions;
  private boundary: BoundaryModel;
  private drawn: DrawnModel;
  private fullscreenId: string | null = null;

  /** The chosen fullscreen presentation; it does not change the grid. */
  get fullscreenCard(): string | null { return this.fullscreenId; }

  /** Present a card across the plane, or restore normal presentation with null. */
  fullscreen(id: string | null): void {
    if (this.disposed) throw new Error('cannot fullscreen a destroyed view');
    if (id !== null && (typeof id !== 'string' || !this.drawn.has(id))) {
      throw new Error(`unknown fullscreen card ${String(id)}`);
    }
    if (this.drags.size > 0 || this.mouseDrag !== null) {
      throw new Error('cannot change fullscreen during a divider gesture');
    }
    this.fullscreenId = id;
    this.render();
  }

  /**
   * One device pixel, in the units the rects are written in.
   *
   * The grid the elements are placed on. A display that draws two pixels per unit
   * halves it; a document without a window - a test, a detached tree - has no
   * grid finer than one unit.
   */
  private get step(): number {
    const dpr = this.host.ownerDocument?.defaultView?.devicePixelRatio;
    return typeof dpr === 'number' && dpr > 0 ? 1 / dpr : 1;
  }

  /**
   * How far past the plane a rule may run to reach the frame around it.
   *
   * Writable, because a host that lets a person change its gap changes this
   * with it. Reads back what it holds, so a host does not have to remember
   * what it set. A value that is not a finite number from 0 is refused, and
   * the value set before stays.
   */
  get bleed(): number {
    // default: `bleed` is optional and documented as 0: a plane without a frame needs no reach.
    return this.options.bleed ?? 0;
  }

  set bleed(px: number) {
    this.options.bleed = measure('bleed', px);
  }
  private prefix: string;
  private cardEls = new Map<string, { el: HTMLElement; card: Card }>();
  /** The device-pixel rects the last paint wrote to the card elements. */
  private paintedRects = new Map<string, Rect>();
  private dividerEls = new Map<string, HTMLElement>();
  private ruleEls = new Map<string, HTMLElement>();
  /**
   * One drag state per pointer id. A single shared field let a second pointer
   * overwrite the first, which moved the wrong boundary and left `data-dragging`
   * set on a divider nobody was holding.
   */
  private drags = new Map<number, DragState>();
  private mouseDrag: DragState | null = null;
  /**
   * The divider a key is addressing, for the length of that key's draw. The
   * keyboard is not a drag, so without this `refile` does not follow the
   * element when the key renumbers, and the sweep removes it from under the
   * focus.
   */
  private pressed: DragState | null = null;
  private mouseDisposers = new Map<HTMLElement, () => void>();
  /**
   * Disarm the double press on a divider, one entry per element.
   *
   * A press that moved the boundary is not the first press of a pair, and every
   * gesture that ends inside a divider's own handlers says so there. A gesture
   * `settle` ends runs through none of them and leaves the element in the host,
   * so the press that started it stays armed and the next press centres the
   * boundary instead of taking hold of it. A gesture `forget` ends needs no
   * entry: that element is removed and the press it armed goes with it.
   */
  private disarms = new Map<HTMLElement, () => void>();
  private observer: ResizeObserver | null = null;
  private observeFrame: number | null = null;
  /**
   * Where the observation of the host size stands: `refused` by the options,
   * `pending` until the animation frame that starts it, `observing`,
   * `unavailable` when the environment has no ResizeObserver at that frame, or
   * `stopped` by `destroy`.
   */
  observation: 'refused' | 'pending' | 'observing' | 'unavailable' | 'stopped' = 'refused';
  private resolution: MediaQueryList | null = null;

  private readonly resolutionChanged = (): void => {
    this.observeResolution();
    this.draw('resize');
  };

  private observeResolution(): void {
    this.resolution?.removeEventListener('change', this.resolutionChanged);
    const win = this.host.ownerDocument.defaultView!;
    this.resolution = win.matchMedia(`(resolution: ${win.devicePixelRatio}dppx)`);
    this.resolution.addEventListener('change', this.resolutionChanged);
  }
  /**
   * A draw of one of the view's own changes that the host was handed and has
   * not performed.
   *
   * Between such a change and that draw the elements are behind the grid by the
   * view's own change, which the gestures were carried through. Only outside it
   * does an element that disagrees with the grid mean the host changed it. A
   * draw `render()` hands over carries a change the host made, so it is not one
   * of these: the elements are then behind by that change and a gesture has to
   * be measured against them.
   */
  private drawing = false;
  /**
   * Whether a change of the view's own that the host has not drawn dropped a
   * line.
   *
   * Dropping one renumbers every line above it, and the number a divider element
   * carries is written by the paint. Until that paint every element but the ones
   * the change carried a gesture through names another boundary.
   */
  private renumbered = false;
  private disposed = false;

  constructor(host: HTMLElement, grid: Soksak, options: ViewOptions) {
    // default: `bleed` is optional and documented as 0, and an absent or null option takes its default.
    if (options.bleed != null) measure('bleed', options.bleed);
    this.host = host;
    this.grid = grid;
    this.options = options;
    // default: `classPrefix` is optional and documented as `sp`.
    this.prefix = options.classPrefix ?? 'sp';
    // default: `boundary` is optional and documented as the grid's own operations.
    this.boundary = options.boundary ?? {
      move: (axis, line, px) => grid.moveBoundary(axis, line, px),
      step: (axis, line, px) => grid.moveBoundary(axis, line, px),
      center: (axis, line) => grid.centerBoundary(axis, line),
      end: () => false,
    };
    // default: `drawn` is optional and documented as the grid's own arrangement: a fullscreen card covers the plane.
    this.drawn = options.drawn ?? {
      has: (id) => grid.card(id) !== undefined,
      rects: (fullscreen) => fullscreen === null ? grid.rects()
        : new Map([[fullscreen, { x: 0, y: 0, w: grid.width, h: grid.height }]]),
      rules: () => grid.rules().map((rule) => ({ ...rule, bleed: true })),
      dividers: () => grid.dividers(),
    };
    this.observeResolution();

    // The start waits for an animation frame, which runs before that frame's
    // observation round: an observation that starts during the round defers its
    // first notifications and WebKit reports a loop error.
    if (SoksakView.observesHost(options, true)) {
      this.observation = 'pending';
      this.observeFrame = host.ownerDocument.defaultView!.requestAnimationFrame(() => {
        this.observeFrame = null;
        if (!SoksakView.observesHost(options, typeof ResizeObserver !== 'undefined')) {
          this.observation = 'unavailable';
          return;
        }
        this.observer = new ResizeObserver(() => this.hostResized(host.clientWidth, host.clientHeight));
        this.observer.observe(host);
        this.observation = 'observing';
      });
    }
    // Skip when the host has no layout: 0x0 would give every card no area.
    if (host.clientWidth > 0 && host.clientHeight > 0) {
      this.grid.resize(host.clientWidth, host.clientHeight);
    }
  }

  /**
   * Whether a view with these options observes its host: the option does not
   * refuse it and the environment has a ResizeObserver to observe with.
   */
  static observesHost(options: ViewOptions, observerAvailable: boolean): boolean {
    return options.observeResize !== false && observerAvailable;
  }

  /**
   * The reaction to one observation of the host size. Returns whether the
   * grid took the size.
   */
  hostResized(width: number, height: number): boolean {
    // A destroyed view has stopped observing; an observation in flight is dropped.
    if (this.disposed) return false;
    // A hidden host reports 0x0. Resizing to that drops every px size to 0
    // and showing the host again does not bring them back.
    if (width <= 0 || height <= 0) return false;
    // A resize moves the boundary a drag is holding. The drag holds the
    // position that boundary stood at when it was pressed, so it has to be
    // carried by the same amount the resize moved it; otherwise the next
    // move puts the boundary where it would have gone on the old plane.
    const live = this.holds();
    const was = live.map((drag) => this.grid.boundaryPos(drag.axis, drag.line));
    this.grid.resize(width, height);
    live.forEach((drag, i) => {
      drag.base += this.grid.boundaryPos(drag.axis, drag.line) - was[i];
      drag.stood = this.grid.boundaryPos(drag.axis, drag.line);
    });
    this.draw('resize');
    return true;
  }

  /** Re-place every element from the grid. Cheap enough to call on every frame of a drag. */
  /**
   * Change the layout, then draw it.
   *
   * The model is changed first, because the rects a host is given have to be
   * the ones about to be drawn. Between that and the draw the page still shows
   * the layout before the change: a whole frame, not a torn one.
   */
  private commit(reason: ChangeReason, change: () => void): void {
    change();
    this.draw(reason);
  }

  /**
   * Draw through the host's commit hook.
   *
   * Every draw goes through here, not only a drag: a host that moves things this
   * view does not draw has to move them for a centre, a merge, a resize and a
   * change it makes itself as well, or those land a frame apart.
   */
  private draw(reason: ChangeReason, host = false): void {
    // A destroyed view draws nothing, and the hook is where a host moves the
    // views it draws itself. Calling it would move them onto the rects of a
    // plane that is gone.
    if (this.disposed) return;
    const fullscreen = this.fullscreenId;
    if (fullscreen !== null && !this.drawn.has(fullscreen)) {
      throw new Error(`unknown fullscreen card ${fullscreen}`);
    }
    const shown = this.drawn.rects(fullscreen);
    // default: a card that a fullscreen box does not show is hidden with an empty rect.
    const rects = new Map(this.grid.cards.map((card) => [card.id, shown.get(card.id) ?? { x: 0, y: 0, w: 0, h: 0 }]));
    const cards = [...this.grid.cards];
    const snapshot: PaintSnapshot = {
      fullscreen,
      cards,
      // The order is asked with the cards of the snapshot: a held draw paints these cards after the grid and the structure of the
      // host may have changed, so an order asked at the paint would name other cards.
      order: this.orderOf(cards),
      shown: new Set(shown.keys()),
      rects,
      rules: fullscreen === null ? [...this.drawn.rules()] : [],
      dividers: fullscreen === null ? [...this.drawn.dividers()] : [],
      width: this.grid.width,
      height: this.grid.height,
      step: this.step,
    };
    let consumed = false;
    const drawn = (): void => {
      if (consumed) return;
      consumed = true;
      if (this.disposed) return;
      // The snapshot is the transaction prepared by the host, so a later input
      // cannot replace this frame before it paints.
      this.drawing = false;
      this.paint(reason, host, snapshot);
    };
    if (!this.options.commit) {
      drawn();
      return;
    }
    // The host places its own views on these rects, so they are the rects the
    // render will write, not the ones the grid computed.
    const step = snapshot.step;
    const on = new Map<string, Rect>();
    for (const [id, rect] of snapshot.rects) on.set(id, onGrid(rect, step));
    // A draw `render()` hands over carries a change the host made, so the
    // elements it leaves behind are behind by that change as well as by any of
    // the view's own, and a gesture was carried through only the view's. The
    // view is not told which call followed a host change, as `settle` is not:
    // every `render()` is one that may have.
    this.drawing = !host;
    this.options.commit(on, drawn, snapshot.dividers.map((divider) => ({ ...divider, ...onGrid(divider, step) })));
  }

  /**
   * Draw the plane.
   *
   * The draw runs through `commit`, so a host that changes the grid itself is
   * told where the cards are going before they are drawn there, as a drag is.
   */
  render(reason: ChangeReason = 'render'): void {
    this.draw(reason, true);
  }

  private paint(reason: ChangeReason, host: boolean, snapshot: PaintSnapshot): void {
    if (this.disposed) return;

    // `render` is the one call the view never makes, so this paint follows a
    // change only the host knows it made. The reason does not say so: the host
    // names it, and every reason is one it may name.
    if (host) this.settle();

    // The width of one device pixel, read for every snapshot because a window moved
    // to another display gets a different one.
    const step = snapshot.step;

    // One measurement for every card. Requesting each card's rect separately
    // rebuilt the whole coordinate system once per card, on every pointer move
    // of a drag.
    const box = snapshot.rects;
    const live = new Set<string>();
    this.paintedRects = new Map();
    for (const card of snapshot.cards) {
      live.add(card.id);
      let held = this.cardEls.get(card.id);
      if (!held) {
        const el = this.options.createCard(card);
        el.style.position = 'absolute';
        el.dataset.cardId = card.id;
        // Rules and dividers are drawn over the cards and carry no z-index, so
        // paint and hit order is tree order. A card element appended after them
        // would cover the grab area of every divider it touches.
        this.host.insertBefore(el, this.firstOverlay());
        held = { el, card };
        this.cardEls.set(card.id, held);
      }
      held.card = card;
      const rect = onGrid(box.get(card.id) as Rect, step);
      held.el.hidden = snapshot.fullscreen !== null && !snapshot.shown.has(card.id);
      held.el.dataset.fullscreen = String(card.id === snapshot.fullscreen);
      place(held.el, rect);
      this.paintedRects.set(card.id, rect);
      // default: `updateCard` is an optional hook; without it the view only places the card.
      this.options.updateCard?.(held.el, card, rect);
    }
    this.arrange(snapshot.order);
    // The card is gone from the grid, so `destroyCard` receives the last copy
    // the view held.
    for (const [id, held] of this.cardEls) {
      if (live.has(id)) continue;
      // default: `destroyCard` is an optional hook; without it the view only removes the element.
      this.options.destroyCard?.(held.el, held.card);
      held.el.remove();
      this.cardEls.delete(id);
    }

    if (this.options.rules !== false) {
      const keep = new Set<string>();
      for (const rule of snapshot.rules) {
        keep.add(rule.key);
        let el = this.ruleEls.get(rule.key);
        if (!el) {
          el = this.host.ownerDocument.createElement('div');
          el.className = `${this.prefix}-rule`;
          el.style.position = 'absolute';
          el.style.pointerEvents = 'none';
          // A rule is keyed by axis, line and whether it spans the whole plane,
          // so an element created under one key never holds another key's values.
          el.dataset.axis = rule.axis;
          el.dataset.virtual = String(rule.virtual);
          this.host.appendChild(el);
          this.ruleEls.set(rule.key, el);
        }
        // default: `bleed` is optional and documented as 0; a rule the host keeps off the frame takes none.
        place(el, onGrid(reach(rule, snapshot.width, snapshot.height, rule.bleed ? this.options.bleed ?? 0 : 0), step));
      }
      this.sweep(this.ruleEls, keep);
    }

    const dividers = snapshot.dividers;
    // A drag that has passed a line no card reads holds a boundary that has been
    // renumbered, and its element is filed under a key no divider has any more.
    // File it under the one it has now, before the sweep takes it away.
    this.refile(dividers, step);
    const keep = new Set<string>();
    for (const divider of dividers) {
      keep.add(divider.key);
      let el = this.dividerEls.get(divider.key);
      if (!el) {
        el = this.makeDivider();
        el.dataset.axis = divider.axis;
        el.dataset.line = String(divider.line);
        this.dividerEls.set(divider.key, el);
      }
      place(el, onGrid(divider, step));
      // default: `updateDivider` is an optional hook; without it the view only places the divider.
      this.options.updateDivider?.(el, divider);
    }
    this.sweep(this.dividerEls, keep);
    // Every element now carries the line the grid has.
    this.renumbered = false;

    // default: `onChange` is an optional listener.
    this.options.onChange?.(reason);
  }

  /**
   * The order of the card elements for `cards`: the order of `order`, the
   * reading order of the grid by default. An order that does not name each
   * card once fails.
   */
  private orderOf(cards: readonly Card[]): readonly string[] {
    const order = this.options.order
      ? this.options.order(cards)
      : [...cards].sort((a, b) => a.r0 - b.r0 || a.c0 - b.c0).map((card) => card.id);
    const ids = new Set(cards.map((card) => card.id));
    const listed = new Set(order);
    if (order.length !== ids.size || listed.size !== ids.size || order.some((id) => !ids.has(id))) {
      const missing = [...ids].filter((id) => !listed.has(id));
      const unknown = [...listed].filter((id) => !ids.has(id));
      throw new Error(
        `order gave ${order.length} cards for the ${ids.size} cards of the grid` +
          (missing.length ? `: missing ${missing.join(', ')}` : '') +
          (unknown.length ? `${missing.length ? ';' : ':'} unknown ${unknown.join(', ')}` : '') +
          (order.length !== listed.size ? `${missing.length || unknown.length ? ';' : ':'} a card given twice` : ''),
      );
    }
    return order;
  }

  /**
   * Put the card elements in the order that orderOf gave for the cards of the
   * snapshot.
   *
   * The elements of the cards whose places agree with the order keep their
   * place, and only the others move: the longest run of elements that already
   * stand in that order stays, and it always holds the element that holds the
   * focus. Moving that element would take the focus from it, and moving any
   * element tears down a frame or a plugin document inside it, so the view
   * moves as few as the order allows.
   */
  private arrange(order: readonly string[]): void {
    const rank = new Map(order.map((id, index) => [id, index]));
    const standing = [...this.host.children].filter(
      // default: a child of the host that is no card element has no card id, so it is not a standing card.
      (el): el is HTMLElement => this.cardEls.get((el as HTMLElement).dataset?.cardId ?? '')?.el === el,
    );
    const ranks = standing.map((el) => rank.get(el.dataset.cardId as string) as number);
    const active = this.host.ownerDocument.activeElement;
    const pinned = standing.findIndex((el) => active !== null && el.contains(active));
    const kept = new Set(keptRun(ranks, pinned).map((index) => standing[index]));
    let next: Element | null = this.firstOverlay();
    for (let index = order.length - 1; index >= 0; index--) {
      const el = (this.cardEls.get(order[index]) as { el: HTMLElement }).el;
      if (!kept.has(el) && el.nextElementSibling !== next) this.host.insertBefore(el, next);
      next = el;
    }
  }

  /**
   * The first rule or divider element in the host, or null when there is none.
   *
   * A card element is inserted before it, so a card created after the rules and
   * dividers still sits under them.
   */
  private firstOverlay(): HTMLElement | null {
    return this.host.querySelector(
      `:scope > .${this.prefix}-rule, :scope > .${this.prefix}-divider`,
    );
  }

  /** Every drag now running, the mouse's included. */
  private holds(): DragState[] {
    const live = [...this.drags.values()];
    if (this.mouseDrag) live.push(this.mouseDrag);
    if (this.pressed) live.push(this.pressed);
    return live;
  }

  /**
   * Run a change that renumbers lines and point every live drag at the line its
   * own boundary now has.
   *
   * A move, a merge and a centring all drop the lines no card reads that they
   * pass, and every line above a dropped one is renumbered. A drag holds a line
   * number, so each one has to be given the number its boundary now stands on,
   * or its next move addresses a different boundary and its element is filed
   * under a key no divider has.
   *
   * `on` is the divider the change addresses. The drags on it follow the
   * position the change returns; every other drag follows the position its own
   * boundary stood at before the change, and its press anchor moves by the same
   * amount the change moved that boundary, as the resize observer does.
   *
   * The line is the nearest one and not an exact match: dropping a line moves
   * what is left of the others by a rounding.
   */
  private carry(change: () => number, on: HTMLElement | null): number {
    const live = this.holds();
    const was = live.map((drag) => this.grid.boundaryPos(drag.axis, drag.line));
    const lines = this.grid.lines('x').length + this.grid.lines('y').length;
    const at = change();
    if (this.grid.lines('x').length + this.grid.lines('y').length !== lines) this.renumbered = true;
    live.forEach((drag, i) => {
      const stands = drag.on === on ? at : was[i];
      let line = drag.line;
      let near = Infinity;
      for (let k = Math.min(drag.line, this.grid.lines(drag.axis).length - 2); k >= 1; k--) {
        const off = Math.abs(this.grid.boundaryPos(drag.axis, k) - stands);
        if (off < near) {
          near = off;
          line = k;
        }
      }
      drag.line = line;
      if (drag.on !== on) drag.base += this.grid.boundaryPos(drag.axis, line) - was[i];
      drag.stood = this.grid.boundaryPos(drag.axis, line);
    });
    return at;
  }

  /**
   * Settle every gesture against a change the view did not make.
   *
   * The host owns the grid, and a card that arrives or leaves renumbers the
   * lines: the number a gesture holds then names another boundary. Nothing told
   * the gesture, so it went on driving that other boundary while `refile` drew
   * its divider there, out from under the finger.
   *
   * Only the host knows such a change happened, and the view is told by
   * `render()` after it has, so there is nothing to carry from. The boundary is
   * matched by where the view last put it: within the width the divider is
   * grabbed at it is still the handle under the finger, and the press anchor
   * follows it; further than that the gesture ends.
   */
  private settle(): void {
    const reach = Math.max(this.grid.gap, this.grid.grabSize);
    for (const drag of this.holds()) {
      const at = this.grid.boundaryPos(drag.axis, drag.line);
      if (this.grid.hasBoundary(drag.axis, drag.line) && Math.abs(at - drag.stood) <= reach) {
        drag.base += at - drag.stood;
        drag.stood = at;
        continue;
      }
      this.release(drag);
    }
  }

  /**
   * Whether the boundary a line names still stands where its divider is drawn.
   *
   * A gesture that starts now has one record of where its boundary was: the
   * element, which the view drew centred on it. A change the host makes moves
   * the boundary and renumbers the lines, and the view is told by `render()`
   * afterwards, so until that render the number the element carries can name
   * another boundary. A press or a key on it would drive that other one, which
   * is the boundary the gesture never took. It is the same distance `settle`
   * measures, against the record a gesture that has not started yet has.
   */
  /**
   * The line a press or a key on this element addresses.
   *
   * The element carries the line the last paint gave it. Between a change the
   * view makes and the draw the host performs, that number is one the change
   * renumbered away: `refile` writes the new one and `refile` runs in the paint.
   * A gesture on the element was carried to the line its boundary now has, so
   * that gesture's line is the one to address. An element no gesture holds was
   * carried through nothing, and `stands` refuses it.
   */
  private lineOf(el: HTMLElement): number {
    const held = this.holds().find((drag) => drag.on === el);
    return held ? held.line : Number(el.dataset.line);
  }

  private stands(el: HTMLElement, axis: Axis, line: number): boolean {
    // The host is holding a draw of the view's own change, so the element is
    // behind by that change and not by one the host made. Where that change
    // dropped a line, only the elements it carried a gesture through name their
    // own boundary still; every other one carries a number the renumber moved,
    // and is measured where it stands.
    if (this.drawing && (!this.renumbered || this.holds().some((drag) => drag.on === el))) {
      return true;
    }
    if (!this.grid.hasBoundary(axis, line)) return false;
    const off = Math.abs(this.grid.boundaryPos(axis, line) - drawnAt(el, axis));
    return off <= Math.max(this.grid.gap, this.grid.grabSize);
  }

  /**
   * End the gesture this state belongs to, without drawing.
   *
   * This runs inside render, and ending a drag draws, which would start that
   * render again from inside itself. The divider is left where it is: nothing
   * holds it any more, so it is an ordinary divider again.
   */
  private release(drag: DragState): void {
    // The press that moved the boundary is not the first press of a pair.
    if (drag.moved) this.disarm(drag.on);
    for (const [pointer, held] of [...this.drags]) if (held === drag) this.drop(pointer);
    if (this.mouseDrag === drag) this.dropMouse();
    if (this.pressed === drag) this.pressed = null;
  }

  /**
   * File the element a drag holds under the key its boundary now has.
   *
   * The key carries the line number, so a renumber leaves the element filed
   * under a key no divider has and the sweep would remove it. That ends the
   * gesture: the pointer capture dies with the element, and an element made in
   * its place cannot pick the drag up.
   *
   * Two dividers can stand on one line, one per stretch of it that cards break
   * on, so the one to file under is the one covering most of the stretch this
   * element already covers. A renumber on the other axis moves the ends of that
   * stretch in the same frame, so the stretches are compared by overlap and not
   * by an exact match.
   */
  private refile(dividers: readonly Divider[], step: number): void {
    const moving: { drag: DragState; was: string }[] = [];
    for (const drag of this.holds()) {
      // More than one gesture can hold one divider, and they hold one boundary
      // between them, so the element moves once.
      if (moving.some((m) => m.drag.on === drag.on)) continue;
      let was: string | undefined;
      for (const [key, el] of this.dividerEls) if (el === drag.on) was = key;
      // The key it is filed under carries a line number, and after a renumber
      // that number belongs to another boundary, so the key can still be one a
      // divider has. What says the element has to move is the line.
      if (was === undefined || dividers.some((d) => d.key === was && d.line === drag.line)) continue;
      moving.push({ drag, was });
    }
    // All of them leave the map before any of them is filed again, because one
    // can want the key another is about to leave.
    for (const { was } of moving) this.dividerEls.delete(was);
    for (const { drag } of moving) {
      let to: Divider | undefined;
      let best = 0;
      for (const d of dividers) {
        if (d.axis !== drag.axis || d.line !== drag.line || this.holding(d.key)) continue;
        const over = across(drag.on, onGrid(d, step), d.axis);
        if (over > best) {
          best = over;
          to = d;
        }
      }
      if (!to) {
        // The boundary it held is gone. It goes the way the sweep takes an
        // element away, because the sweep no longer sees it.
        this.forget(drag.on);
        continue;
      }
      const sitting = this.dividerEls.get(to.key);
      if (sitting !== undefined) this.forget(sitting);
      this.dividerEls.set(to.key, drag.on);
      drag.on.dataset.line = String(to.line);
    }
  }

  /** Ends the double-press wait of a divider. Every divider element has one from its creation. */
  private disarm(el: HTMLElement): void {
    const disarm = this.disarms.get(el);
    if (!disarm) throw new Error('a divider element has no double-press state');
    disarm();
  }

  /** Whether a gesture holds the element filed under this key. */
  private holding(key: string): boolean {
    const el = this.dividerEls.get(key);
    return el !== undefined && this.holds().some((drag) => drag.on === el);
  }

  /** Drop what holds this element, remove its listeners, remove it. */
  private forget(el: HTMLElement): void {
    // The drag is dropped rather than ended. This runs inside render, and
    // ending a drag draws, which would start that render again from inside
    // itself, on a grid the merge has changed.
    for (const [pointer, drag] of [...this.drags]) if (drag.on === el) this.drop(pointer);
    // The mouse listeners are on the document, so removing the element does
    // not remove them. Left behind, they keep driving the boundary of a
    // divider that is gone, and they accumulate one pair per divider. The
    // disposer drops that divider's mouse drag before it removes them.
    // default: the sweep also removes card elements, which have no mouse listeners; every divider has them.
    this.mouseDisposers.get(el)?.();
    this.disarms.delete(el);
    el.remove();
  }

  private sweep(map: Map<string, HTMLElement>, keep: Set<string>): void {
    for (const [k, el] of map) {
      if (keep.has(k)) continue;
      this.forget(el);
      map.delete(k);
    }
  }

  /**
   * Whether anything still holds this divider.
   *
   * More than one pointer can hold one divider, and the mouse can hold it as
   * well. Letting go of one of them is not letting go of the divider.
   */
  private held(el: HTMLElement): boolean {
    if (this.mouseDrag?.on === el) return true;
    for (const drag of this.drags.values()) if (drag.on === el) return true;
    return false;
  }

  /** A divider carries `data-dragging` for as long as anything holds it. */
  private mark(el: HTMLElement): void {
    if (this.held(el)) el.dataset.dragging = 'true';
    else delete el.dataset.dragging;
  }

  /** Drop a mouse drag: the divider stops being held and nothing is drawn. */
  private dropMouse(): DragState | null {
    const drag = this.mouseDrag;
    if (!drag) return null;
    this.mouseDrag = null;
    this.mark(drag.on);
    return drag;
  }

  /** Drop a pointer drag: the capture is released and nothing is drawn. */
  private drop(pointer: number): DragState | null {
    const drag = this.drags.get(pointer);
    if (!drag) return null;
    this.drags.delete(pointer);
    try {
      drag.on.releasePointerCapture(pointer);
    } catch {
      /* the pointer may already be gone */
    }
    this.mark(drag.on);
    return drag;
  }

  /**
   * End a mouse drag.
   *
   * A mouse drag ends here on mouseup and when the button is released
   * elsewhere. A divider that is swept away, and destroy, drop the drag
   * instead, because a divider that is gone has nothing to draw. It ends the
   * way a pointer drag ends: the divider stops carrying `data-dragging`,
   * boundaries that now coincide are merged, and the last render reports the
   * reason drag. Returns whether the boundary moved.
   */
  private endMouse(): boolean {
    const drag = this.dropMouse();
    if (!drag) return false;
    // The boundary it held is folded away, so no drag is on the divider the
    // merge addresses; a drag that stood where it stood keeps it.
    let merged = false;
    this.carry(() => {
      merged = this.boundary.end(drag.axis, drag.line);
      return 0;
    }, null);
    this.draw(merged ? 'merge' : 'drag');
    return drag.moved;
  }

  /**
   * End a drag and report whether it moved the boundary.
   *
   * Every way a drag can end runs through here: pointerup, pointercancel, the
   * capture being lost, the divider being swept, and destroy.
   */
  private end(pointer: number): boolean {
    const drag = this.drop(pointer);
    if (!drag) return false;
    if (this.disposed) return drag.moved;
    // The boundary it held is folded away, so no drag is on the divider the
    // merge addresses; a drag that stood where it stood keeps it.
    let merged = false;
    this.carry(() => {
      merged = this.boundary.end(drag.axis, drag.line);
      return 0;
    }, null);
    this.draw(merged ? 'merge' : 'drag');
    return drag.moved;
  }

  /**
   * Dividers are reused across renders. Rebuilding one mid-drag drops its
   * pointer capture: the boundary jumps once and then stops responding.
   */
  private makeDivider(): HTMLElement {
    const el = this.host.ownerDocument.createElement('div');
    el.className = `${this.prefix}-divider`;
    el.style.position = 'absolute';
    el.style.touchAction = 'none';
    el.tabIndex = 0;
    el.setAttribute('role', 'separator');

    // preventDefault on pointerdown suppresses the compatibility mouse events,
    // so `dblclick` never arrives. Detect the second press here instead.
    let lastTap = -Infinity;
    // The pointer whose press set `lastTap`. While that press is still down a
    // press landing now is a second finger and not the second of a pair; once it
    // has ended, whether it was released or dropped, the pair is open again.
    let tapId = -1;

    el.addEventListener('pointerdown', (e: PointerEvent) => {
      // Only the primary button drags, as on the mouse path. A press of any
      // other button reports button 2 or 1 and its move reports the same
      // buttons bitmask a drag does, so without this it moves the boundary.
      if (this.disposed || e.button !== 0) return;
      e.preventDefault();
      const axis = el.dataset.axis as Axis;
      const line = this.lineOf(el);
      // The element still carries the line the last paint gave it. A change the
      // host has made since names another boundary with it, and this press would
      // take hold of that one.
      if (!this.stands(el, axis, line)) return;
      // A press with this pointer already down is a press the release of which
      // was never seen, as on the mouse path. Dropping it leaves no divider
      // marked as held with no drag behind it, which is a state nothing clears.
      // The press that moved the boundary is not the first press of a pair, and
      // the divider it armed is the one it was on, which is another divider
      // whenever this pointer was last pressed on one.
      const stale = this.drop(e.pointerId);
      if (stale?.moved) this.disarm(stale.on);
      // A press that lands while the press before it is still down is a second
      // finger, not the second press of a pair.
      if (this.drags.get(tapId)?.on !== el && e.timeStamp - lastTap < DOUBLE_TAP_MS) {
        lastTap = -Infinity;
        this.carry(() => this.boundary.center(axis, line), el);
        this.draw('center');
        return;
      }
      lastTap = e.timeStamp;
      tapId = e.pointerId;
      try {
        el.setPointerCapture(e.pointerId);
      } catch {
        // setPointerCapture throws if the pointer is gone. Start the drag anyway.
      }
      el.dataset.dragging = 'true';
      this.drags.set(e.pointerId, {
        on: el,
        axis,
        line,
        from: axis === 'x' ? e.clientX : e.clientY,
        base: this.grid.boundaryPos(axis, line),
        stood: this.grid.boundaryPos(axis, line),
        moved: false,
      });
    });

    el.addEventListener('pointermove', (e: PointerEvent) => {
      if (this.disposed) return;
      const drag = this.drags.get(e.pointerId);
      // Only the divider that started the drag continues it, and only while a
      // button is down. A drag whose divider is swept away never sees its own
      // pointerup, and the mouse is always pointer 1: without both checks that
      // one entry drags every other divider on a plain hover.
      if (!drag || drag.on !== el) return;
      if (e.buttons === 0) {
        // The press that moved the boundary is not the first of a pair, on this
        // exit as on pointerup. This one is taken when the release itself was
        // never delivered.
        if (this.end(e.pointerId)) lastTap = -Infinity;
        return;
      }
      if (this.drags.get(e.pointerId) !== drag) return;
      const now = drag.axis === 'x' ? e.clientX : e.clientY;
      if (Math.abs(now - drag.from) > 2) drag.moved = true;
      this.commit('drag', () =>
        this.carry(
          () => this.boundary.move(drag.axis, drag.line, drag.base + (now - drag.from)),
          el,
        ),
      );
    });

    const stop = (e: PointerEvent): void => {
      if (this.drags.get(e.pointerId)?.on !== el) return;
      if (this.end(e.pointerId)) lastTap = -Infinity;
    };
    el.addEventListener('pointerup', stop);
    el.addEventListener('pointercancel', stop);
    // The browser drops the capture when the element leaves the document, and
    // then no pointerup reaches it.
    el.addEventListener('lostpointercapture', stop);

    // The public DOM command contract sends mouse events. Keep the same divider
    // state machine available for that contract without changing the grid API.
    const ownerDocument = el.ownerDocument;
    // The second press of a double press centres the boundary, as it does on the
    // pointer path. A press that moved the boundary is not the first of a pair.
    let lastPress = -Infinity;
    const mouseDown = (e: MouseEvent): void => {
      if (this.disposed || e.button !== 0) return;
      e.preventDefault();
      const axis = el.dataset.axis as Axis;
      const line = this.lineOf(el);
      // As on the pointer path: the line the element carries can name another
      // boundary since the last paint, and this press would take hold of that one.
      if (!this.stands(el, axis, line)) return;
      // A press with one already held is a press the release of which was never
      // seen. Dropping it leaves no divider marked as held with no drag behind
      // it, which is a state nothing ever clears. As on the other two exits, the
      // press that moved the boundary is not the first of a pair.
      // The press that moved the boundary is not the first of a pair — and the
      // divider it armed is the one it was on, which is another divider whenever
      // the mouse was last pressed on one.
      const stale = this.dropMouse();
      if (stale?.moved) this.disarm(stale.on);
      if (e.timeStamp - lastPress < DOUBLE_TAP_MS) {
        lastPress = -Infinity;
        this.carry(() => this.boundary.center(axis, line), el);
        this.draw('center');
        return;
      }
      lastPress = e.timeStamp;
      el.dataset.dragging = 'true';
      this.mouseDrag = {
        on: el,
        axis,
        line,
        from: axis === 'x' ? e.clientX : e.clientY,
        base: this.grid.boundaryPos(axis, line),
        stood: this.grid.boundaryPos(axis, line),
        moved: false,
      };
    };
    const mouseMove = (e: MouseEvent): void => {
      const drag = this.mouseDrag;
      if (this.disposed || !drag || drag.on !== el) return;
      if (e.buttons === 0) {
        // As on mouseup: a press that moved the boundary is not the first of a
        // pair. This exit is taken when the release itself was never delivered.
        if (this.endMouse()) lastPress = -Infinity;
        return;
      }
      if (this.mouseDrag !== drag) return;
      const now = drag.axis === 'x' ? e.clientX : e.clientY;
      if (Math.abs(now - drag.from) > 2) drag.moved = true;
      this.commit('drag', () =>
        this.carry(
          () => this.boundary.move(drag.axis, drag.line, drag.base + (now - drag.from)),
          el,
        ),
      );
    };
    const mouseUp = (e: MouseEvent): void => {
      // Releasing another button while the primary one is still held does not
      // end the drag. mouseMove ends it when the primary button goes up.
      if (e.button !== 0) return;
      if (this.mouseDrag?.on !== el) return;
      if (this.endMouse()) lastPress = -Infinity;
    };
    el.addEventListener('mousedown', mouseDown);
    ownerDocument.addEventListener('mousemove', mouseMove);
    ownerDocument.addEventListener('mouseup', mouseUp);
    const disposeMouse = (): void => {
      if (this.mouseDrag?.on === el) this.dropMouse();
      el.removeEventListener('mousedown', mouseDown);
      ownerDocument.removeEventListener('mousemove', mouseMove);
      ownerDocument.removeEventListener('mouseup', mouseUp);
      this.mouseDisposers.delete(el);
    };
    this.mouseDisposers.set(el, disposeMouse);
    this.disarms.set(el, () => {
      lastTap = -Infinity;
      lastPress = -Infinity;
    });

    el.addEventListener('keydown', (e: KeyboardEvent) => {
      if (this.disposed) return;
      const axis = el.dataset.axis as Axis;
      const line = this.lineOf(el);
      // As on the two press paths: the line the element carries can name another
      // boundary since the last paint, and this key would drive that one.
      if (!this.stands(el, axis, line)) return;
      // The record is set before the change runs, because that is when the line
      // each gesture holds is resolved.
      const held: DragState = {
        on: el,
        axis,
        line,
        from: 0,
        base: 0,
        stood: this.grid.boundaryPos(axis, line),
        moved: false,
      };
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        this.pressed = held;
        try {
          this.carry(() => this.boundary.center(axis, line), el);
          this.draw('center');
        } finally {
          this.pressed = null;
        }
        return;
      }
      const step = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[e.key];
      if (step === undefined) return;
      e.preventDefault();
      this.pressed = held;
      try {
        this.commit('drag', () =>
          this.carry(
            () => this.boundary.step(axis, line, this.grid.boundaryPos(axis, line) + step * 8),
            el,
          ),
        );
      } finally {
        this.pressed = null;
      }
    });

    this.host.appendChild(el);
    return el;
  }

  /**
   * The rect the last paint wrote to a card's element, if the card is painted.
   *
   * With a `commit` hook the grid can hold a newer layout than the elements
   * show until its draw runs. Decorations drawn beside the cards read this rect
   * so they stay with the painted cards instead of the grid.
   */
  painted(id: string): Rect | undefined {
    return this.paintedRects.get(id);
  }

  /** The element currently showing a card, if any. */
  element(id: string): HTMLElement | undefined {
    return this.cardEls.get(id)?.el;
  }

  destroy(): void {
    this.disposed = true;
    for (const dispose of [...this.mouseDisposers.values()]) dispose();
    this.mouseDrag = null;
    for (const pointer of [...this.drags.keys()]) this.end(pointer);
    if (this.observeFrame !== null) this.host.ownerDocument.defaultView!.cancelAnimationFrame(this.observeFrame);
    this.observeFrame = null;
    this.observer?.disconnect();
    this.observer = null;
    this.observation = 'stopped';
    this.resolution?.removeEventListener('change', this.resolutionChanged);
    this.resolution = null;
    for (const held of this.cardEls.values()) {
      // default: `destroyCard` is an optional hook; without it the view only removes the element.
      this.options.destroyCard?.(held.el, held.card);
      held.el.remove();
    }
    this.cardEls.clear();
    for (const el of this.dividerEls.values()) el.remove();
    this.dividerEls.clear();
    this.disarms.clear();
    for (const el of this.ruleEls.values()) el.remove();
    this.ruleEls.clear();
  }
}

/**
 * Where the view last drew this divider's boundary, in px along its axis.
 *
 * The element is drawn centred on the boundary, so its middle across the axis is
 * where the view put that boundary at the last paint. A change the host makes
 * after that paint does not reach the element, so this is what a gesture
 * starting now measures against.
 */
function drawnAt(el: HTMLElement, axis: Axis): number {
  const start = Number.parseFloat(axis === 'x' ? el.style.left : el.style.top);
  const size = Number.parseFloat(axis === 'x' ? el.style.width : el.style.height);
  return start + size / 2;
}

/**
 * How much of this rect the element is already drawn across.
 *
 * The coordinates across the line are the ones the element was last drawn with.
 * They tell two dividers standing on one line apart. A renumber on the other
 * axis moves the ends of the stretch in the same frame, so the answer is the
 * length the two share and not whether they match.
 */
function across(el: HTMLElement, rect: Rect, axis: Axis): number {
  const start = Number.parseFloat(axis === 'x' ? el.style.top : el.style.left);
  const end = start + Number.parseFloat(axis === 'x' ? el.style.height : el.style.width);
  const lo = axis === 'x' ? rect.y : rect.x;
  const hi = lo + (axis === 'x' ? rect.h : rect.w);
  return Math.min(end, hi) - Math.max(start, lo);
}

/**
 * Put a rect on the device's pixel grid.
 *
 * Sizes come from ratios, so an edge lands between two pixels, and everything
 * downstream then rounds on its own: the browser spreads a one pixel border over
 * two rows, and a native view placed on the same rect covers a different set of
 * pixels than that border did. This function is the one place that decides, and
 * every rect the view writes or reports passes through it.
 *
 * Edges are quantised, not sizes. Two cards that meet at a boundary derive their
 * facing edges from that one number, so both land on the same pixel and the
 * plane stays exactly covered; a width is whatever its two edges leave.
 */
function onGrid(rect: Rect, step: number): Rect {
  const x = Math.round(rect.x / step) * step;
  const y = Math.round(rect.y / step) * step;
  return {
    x,
    y,
    w: Math.round((rect.x + rect.w) / step) * step - x,
    h: Math.round((rect.y + rect.h) / step) * step - y,
  };
}

/**
 * Write the four position values that changed.
 *
 * A drag moves a handful of elements and leaves the rest where they are, so
 * comparing first turns a write per element per frame into a write per element
 * that moved. The last values are read back from the element, so nothing else
 * has to remember them.
 */
function place(el: HTMLElement, rect: Rect): void {
  const s = el.style;
  const left = `${rect.x}px`;
  const top = `${rect.y}px`;
  const width = `${rect.w}px`;
  const height = `${rect.h}px`;
  if (s.left !== left) s.left = left;
  if (s.top !== top) s.top = top;
  if (s.width !== width) s.width = width;
  if (s.height !== height) s.height = height;
}

/**
 * The indexes of a longest increasing run of `ranks`, in order, that holds the
 * index `pinned` when it is 0 or above: the elements that keep their place
 * while the others move around them.
 */
function keptRun(ranks: readonly number[], pinned: number): number[] {
  const fits = (index: number): boolean =>
    pinned < 0 || index === pinned || (index < pinned ? ranks[index] < ranks[pinned] : ranks[index] > ranks[pinned]);
  const length: number[] = [];
  const before: number[] = [];
  let best = -1;
  for (let index = 0; index < ranks.length; index++) {
    length[index] = 0;
    before[index] = -1;
    if (!fits(index)) continue;
    length[index] = 1;
    for (let earlier = 0; earlier < index; earlier++) {
      if (length[earlier] > 0 && ranks[earlier] < ranks[index] && length[earlier] + 1 > length[index]) {
        length[index] = length[earlier] + 1;
        before[index] = earlier;
      }
    }
    if (best < 0 || length[index] > length[best]) best = index;
  }
  const run: number[] = [];
  for (let index = best; index >= 0; index = before[index]) run.unshift(index);
  return run;
}
