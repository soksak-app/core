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
export declare class SoksakView {
    private host;
    private grid;
    private options;
    private boundary;
    private drawn;
    private fullscreenId;
    /** The chosen fullscreen presentation; it does not change the grid. */
    get fullscreenCard(): string | null;
    /** Present a card across the plane, or restore normal presentation with null. */
    fullscreen(id: string | null): void;
    /**
     * One device pixel, in the units the rects are written in.
     *
     * The grid the elements are placed on. A display that draws two pixels per unit
     * halves it; a document without a window - a test, a detached tree - has no
     * grid finer than one unit.
     */
    private get step();
    /**
     * How far past the plane a rule may run to reach the frame around it.
     *
     * Writable, because a host that lets a person change its gap changes this
     * with it. Reads back what it holds, so a host does not have to remember
     * what it set. A value that is not a finite number from 0 is refused, and
     * the value set before stays.
     */
    get bleed(): number;
    set bleed(px: number);
    private prefix;
    private cardEls;
    /** The device-pixel rects the last paint wrote to the card elements. */
    private paintedRects;
    private dividerEls;
    private ruleEls;
    /**
     * One drag state per pointer id. A single shared field let a second pointer
     * overwrite the first, which moved the wrong boundary and left `data-dragging`
     * set on a divider nobody was holding.
     */
    private drags;
    private mouseDrag;
    /**
     * The divider a key is addressing, for the length of that key's draw. The
     * keyboard is not a drag, so without this `refile` does not follow the
     * element when the key renumbers, and the sweep removes it from under the
     * focus.
     */
    private pressed;
    private mouseDisposers;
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
    private disarms;
    private observer;
    private observeFrame;
    /**
     * Where the observation of the host size stands: `refused` by the options,
     * `pending` until the animation frame that starts it, `observing`,
     * `unavailable` when the environment has no ResizeObserver at that frame, or
     * `stopped` by `destroy`.
     */
    observation: 'refused' | 'pending' | 'observing' | 'unavailable' | 'stopped';
    private resolution;
    private readonly resolutionChanged;
    private observeResolution;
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
    private drawing;
    /**
     * Whether a change of the view's own that the host has not drawn dropped a
     * line.
     *
     * Dropping one renumbers every line above it, and the number a divider element
     * carries is written by the paint. Until that paint every element but the ones
     * the change carried a gesture through names another boundary.
     */
    private renumbered;
    private disposed;
    constructor(host: HTMLElement, grid: Soksak, options: ViewOptions);
    /**
     * Whether a view with these options observes its host: the option does not
     * refuse it and the environment has a ResizeObserver to observe with.
     */
    static observesHost(options: ViewOptions, observerAvailable: boolean): boolean;
    /**
     * The reaction to one observation of the host size. Returns whether the
     * grid took the size.
     */
    hostResized(width: number, height: number): boolean;
    /** Re-place every element from the grid. Cheap enough to call on every frame of a drag. */
    /**
     * Change the layout, then draw it.
     *
     * The model is changed first, because the rects a host is given have to be
     * the ones about to be drawn. Between that and the draw the page still shows
     * the layout before the change: a whole frame, not a torn one.
     */
    private commit;
    /**
     * Draw through the host's commit hook.
     *
     * Every draw goes through here, not only a drag: a host that moves things this
     * view does not draw has to move them for a centre, a merge, a resize and a
     * change it makes itself as well, or those land a frame apart.
     */
    private draw;
    /**
     * Draw the plane.
     *
     * The draw runs through `commit`, so a host that changes the grid itself is
     * told where the cards are going before they are drawn there, as a drag is.
     */
    render(reason?: ChangeReason): void;
    private paint;
    /**
     * The order of the card elements for `cards`: the order of `order`, the
     * reading order of the grid by default. An order that does not name each
     * card once fails.
     */
    private orderOf;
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
    private arrange;
    /**
     * The first rule or divider element in the host, or null when there is none.
     *
     * A card element is inserted before it, so a card created after the rules and
     * dividers still sits under them.
     */
    private firstOverlay;
    /** Every drag now running, the mouse's included. */
    private holds;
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
    private carry;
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
    private settle;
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
    private lineOf;
    private stands;
    /**
     * End the gesture this state belongs to, without drawing.
     *
     * This runs inside render, and ending a drag draws, which would start that
     * render again from inside itself. The divider is left where it is: nothing
     * holds it any more, so it is an ordinary divider again.
     */
    private release;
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
    private refile;
    /** Ends the double-press wait of a divider. Every divider element has one from its creation. */
    private disarm;
    /** Whether a gesture holds the element filed under this key. */
    private holding;
    /** Drop what holds this element, remove its listeners, remove it. */
    private forget;
    private sweep;
    /**
     * Whether anything still holds this divider.
     *
     * More than one pointer can hold one divider, and the mouse can hold it as
     * well. Letting go of one of them is not letting go of the divider.
     */
    private held;
    /** A divider carries `data-dragging` for as long as anything holds it. */
    private mark;
    /** Drop a mouse drag: the divider stops being held and nothing is drawn. */
    private dropMouse;
    /** Drop a pointer drag: the capture is released and nothing is drawn. */
    private drop;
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
    private endMouse;
    /**
     * End a drag and report whether it moved the boundary.
     *
     * Every way a drag can end runs through here: pointerup, pointercancel, the
     * capture being lost, the divider being swept, and destroy.
     */
    private end;
    /**
     * Dividers are reused across renders. Rebuilding one mid-drag drops its
     * pointer capture: the boundary jumps once and then stops responding.
     */
    private makeDivider;
    /**
     * The rect the last paint wrote to a card's element, if the card is painted.
     *
     * With a `commit` hook the grid can hold a newer layout than the elements
     * show until its draw runs. Decorations drawn beside the cards read this rect
     * so they stay with the painted cards instead of the grid.
     */
    painted(id: string): Rect | undefined;
    /** The element currently showing a card, if any. */
    element(id: string): HTMLElement | undefined;
    destroy(): void;
}
