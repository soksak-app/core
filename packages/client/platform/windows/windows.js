// Local endpoint transport of Windows: a named pipe.
export const name = "windows";
export const transport = "pipe";

/** The number of the next address of this process, so two addresses of one label never share a pipe name. */
let next = 0;

/**
 * Creates a named pipe name per call. The pipe is removed when the server closes, so remove has nothing to do. A pipe that
 * `net.createServer` listens on has the default security descriptor of the system, because Node sets no descriptor of its own:
 * the address is owner-only only on the other systems.
 */
export function createAddress(label) {
  next += 1;
  return { address: `\\\\.\\pipe\\${label}-${process.pid}-${next}`, remove: () => {} };
}
