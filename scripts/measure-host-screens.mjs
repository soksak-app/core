// Measures one screen of the workbench on every host against the page host (#F2181): element rects, text ink, colors and pixel regions.
//   node scripts/measure-host-screens.mjs --out <folder> --screen <name> [--reference <host>] [--window <name>] <host> <config dir> <app bundle>...
import { isProgram } from "./program.mjs";

const missingImplementation = () => { throw new Error("measure-host-screens: not implemented"); };
export const parseArguments = missingImplementation;
export const colorDelta = missingImplementation;
export const causeOf = missingImplementation;
export const compareScreens = missingImplementation;
export const inkRows = missingImplementation;
export const regionRows = missingImplementation;
export const markdownReport = missingImplementation;

if (isProgram(import.meta.url)) process.exitCode = 2;
