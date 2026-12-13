// The commands of the tools of macOS that the verification scripts run: each function returns the program and the arguments of one
// tool, `[program, args]`, and runs nothing. scripts/platform/platform.js selects this table for the platform `darwin`
// (systemCommand).
// The paths of a macOS application are POSIX paths on every computer that builds the command.
import { join } from 'node:path/posix';
import { fileURLToPath } from 'node:url';

/** Prints the password of the generic keychain item of the service `service` with security. */
export function keychainSecret(service) {
  return ['security', ['find-generic-password', '-s', service, '-w']];
}

/** Prints the memory footprint of process pid in bytes, by category, with footprint. */
export function memoryFootprint(pid) {
  return ['footprint', ['-p', String(pid), '-f', 'bytes']];
}

/** Copies the application bundle `from` to `to` with ditto, which keeps its attributes and its signature. */
export function applicationCopy(from, to) {
  return ['ditto', [from, to]];
}

/** Writes the release zip `zip` of the application bundle `application` as the release does, with the bundle as its top folder. */
export function applicationRelease(application, zip) {
  return ['ditto', ['-c', '-k', '--keepParent', application, zip]];
}

/** Sets the version (CFBundleShortVersionString) in the Info.plist of the application bundle `application` with plutil. */
export function applicationVersionWrite(application, version) {
  return ['plutil', ['-replace', 'CFBundleShortVersionString', '-string', version, join(application, 'Contents', 'Info.plist')]];
}

/** Prints the version (CFBundleShortVersionString) of the Info.plist of the application bundle `application` with plutil. */
export function applicationVersionRead(application) {
  return ['plutil', ['-extract', 'CFBundleShortVersionString', 'raw', join(application, 'Contents', 'Info.plist')]];
}

/** Signs the application bundle `application` and its executables again with an ad hoc signature with codesign. */
export function applicationSign(application) {
  return ['codesign', ['--force', '--deep', '--sign', '-', application]];
}

/** Prints one JSON line {text, x, y, w, h} for each text line that the Vision text recognition finds in the image `png`, in pixels. */
export function textBoxes(png) {
  return ['swift', [fileURLToPath(new URL('./text-boxes.swift', import.meta.url)), png]];
}

/** Runs screen-pixels.swift: `diff <a.png> <b.png> <threshold>` prints the regions where two captures differ, `sample <png> <boxes.json>` the colors and ink box of each box. */
export function screenPixels(...values) {
  return ['swift', [fileURLToPath(new URL('./screen-pixels.swift', import.meta.url)), ...values]];
}
