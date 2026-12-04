/**
 * Card types.
 *
 * Every element on the plane is a card: sidebar, rail, and pane use one type.
 * A card occupies a span of slots on each axis.
 *
 * `fixed` sets whether the layout may split, close or move the card.
 * `width` and `height` set how many px a card is drawn at when the plane has
 * the room; otherwise the card takes a share of what is left.
 */
/** Span keys for an axis. */
export const SPAN = {
    x: ['c0', 'c1'],
    y: ['r0', 'r1'],
};
/** Span keys for the other axis. */
export const AXES = ['x', 'y'];
export const axisOf = (side) => side === 'left' || side === 'right' ? 'x' : 'y';
/** True when the side is before the card on its axis. */
export const isAhead = (side) => side === 'left' || side === 'top';
/** Number of slots the card spans on an axis. */
export const spanOf = (card, axis) => {
    const [lo, hi] = SPAN[axis];
    return card[hi] - card[lo];
};
/**
 * The px size set on an axis, or null when the card takes a share. The size belongs to the card of the tree, so the cells that the
 * lines of other cuts draw across the card do not change it.
 */
export function fixedSize(card, axis) {
    const size = axis === 'x' ? card.width : card.height;
    return typeof size === 'number' && Number.isFinite(size) ? Math.max(0, size) : null;
}
/** The axis that is not this one. */
export function other(axis) {
    return axis === 'x' ? 'y' : 'x';
}
/** Every side a card can be split toward. */
export const SIDES = ['left', 'right', 'top', 'bottom'];
/** The text of a value in a refusal: a number as JavaScript writes it, another value as JSON. */
export function valueText(value) {
    return typeof value === 'number' ? String(value) : JSON.stringify(value);
}
/** A number option: a finite number from 0; another value is refused with the name of the option. */
export function measure(name, value) {
    if (typeof value !== 'number' || !Number.isFinite(value) || value < 0) {
        throw new Error(`soksak: ${name} is ${valueText(value)}; use a finite number from 0`);
    }
    return value;
}
