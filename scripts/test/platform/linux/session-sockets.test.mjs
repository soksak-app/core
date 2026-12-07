// The sockets of a Linux display session lie in a socket folder in the folder of the temporary folders of the runs, not in the
// session folder of the run: the end-to-end runner keeps its session folder under target/e2e of the checkout, whose path has any
// length, and a unix socket path holds at most 107 bytes. A socket path over the limit is refused before any daemon starts, with
// the path, its length and the limit, because a daemon reports it only as a failed start.
import assert from 'node:assert/strict';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { processFolderRoot } from '../../../platform/linux/linux.mjs';
import { checkSocketPath, SOCKET_PATH_LIMIT, sessionSocketFolder, socketFolders } from '../../../platform/linux/session.mjs';

/** A checkout path of `length` bytes. */
function checkout(length) {
  return `/${'c'.repeat(length - 1)}`;
}

/** The session folder of an end-to-end run of the checkout `root`, as scripts/test-app.mjs makes it. */
function e2eSessionFolder(root) {
  return join(root, 'target', 'e2e', '20261206T000000-abcdef', 'session');
}

/** The socket paths that the daemons of a session create in the folders `folders`, with random names of their length. */
function socketPaths(folders) {
  return [join(folders.bus, `dbus-${'r'.repeat(10)}`), join(folders.keyring, 'keyring', 'control'), join(folders.ibus, 'ibus', `dbus-${'r'.repeat(8)}`)];
}

test('the limit of a socket path is the size of sun_path of Linux without its terminating NUL', () => {
  assert.equal(SOCKET_PATH_LIMIT, 107);
});

test('the sockets of a session of a checkout with a long path lie in the socket folder within the limit', () => {
  const root = checkout(120);
  const session = e2eSessionFolder(root);
  const sockets = sessionSocketFolder(session);
  assert.equal(dirname(sockets), processFolderRoot());
  assert.match(sockets, /\/soksak-sockets-[0-9a-f]{16}$/);
  const folders = socketFolders(sockets);
  for (const path of socketPaths(folders)) {
    assert.ok(path.startsWith(`${sockets}/`), `${path} lies outside the socket folder ${sockets}`);
    assert.equal(path.startsWith(root), false, `${path} lies in the checkout ${root}`);
    assert.ok(Buffer.byteLength(path) <= SOCKET_PATH_LIMIT, `${path} is over the limit of ${SOCKET_PATH_LIMIT} bytes`);
  }
  // The keyring control socket in the session folder of the run, where the run placed it before, is over the limit for this checkout.
  const inSession = join(session, 'keyring', 'runtime', 'keyring', 'control');
  assert.throws(() => checkSocketPath(inSession),
    { message: `socket path ${inSession} is ${Buffer.byteLength(inSession)} bytes, over the limit of 107 bytes of a unix socket address` });
});

test('the socket folder of a session folder depends on its path and not on the length of its checkout', () => {
  const short = sessionSocketFolder(e2eSessionFolder(checkout(10)));
  const long = sessionSocketFolder(e2eSessionFolder(checkout(400)));
  assert.notEqual(short, long);
  assert.equal(long.length, short.length);
  assert.equal(sessionSocketFolder(e2eSessionFolder(checkout(400))), long);
});

test('a socket path within the limit is accepted and one over it is refused with the path, its length and the limit', () => {
  const fits = `/${'p'.repeat(106)}`;
  assert.equal(checkSocketPath(fits), fits);
  const over = `/${'p'.repeat(107)}`;
  assert.throws(() => checkSocketPath(over), { message: `socket path ${over} is 108 bytes, over the limit of 107 bytes of a unix socket address` });
  // The length counts bytes: each 'é' is 2 bytes in UTF-8.
  const wide = `/${'é'.repeat(54)}`;
  assert.throws(() => checkSocketPath(wide), { message: `socket path ${wide} is 109 bytes, over the limit of 107 bytes of a unix socket address` });
});

test('a socket folder whose sockets do not fit the limit is refused before any daemon starts', () => {
  const sockets = checkout(100);
  assert.throws(() => socketFolders(sockets),
    { message: `socket path ${sockets}/dbus-xxxxxxxxxx is 116 bytes, over the limit of 107 bytes of a unix socket address` });
});
