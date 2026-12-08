import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { X509Certificate, createPrivateKey } from "node:crypto";
import { copyFileSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const FIXTURES = fileURLToPath(new URL("./fixtures/create-test-certificates/", import.meta.url));
const DAY_MS = 86_400_000;
// The target builds its Go program before it runs it, which takes longer than the limit of a native-process case when the build cache
// of the machine does not hold the packages of crypto/x509 yet.
const LIMIT_MS = 120_000;

/** The tag and the content bounds of the DER value at the offset. */
function value(der, offset) {
  let length = der[offset + 1];
  let start = offset + 2;
  if (length & 0x80) {
    const count = length & 0x7f;
    length = 0;
    for (let index = 0; index < count; index += 1) length = length * 256 + der[start + index];
    start += count;
  }
  return { tag: der[offset], start, end: start + length };
}

/** The values inside the content of a constructed DER value. */
function children(der, parent) {
  const found = [];
  for (let offset = parent.start; offset < parent.end; offset = found.at(-1).end) found.push(value(der, offset));
  return found;
}

/** The dotted text of the content of a DER object identifier. */
function objectIdentifier(bytes) {
  const parts = [Math.floor(bytes[0] / 40), bytes[0] % 40];
  let part = 0;
  for (const byte of bytes.subarray(1)) {
    part = part * 128 + (byte & 0x7f);
    if ((byte & 0x80) === 0) {
      parts.push(part);
      part = 0;
    }
  }
  return parts.join(".");
}

/** The extensions of an X.509 certificate (RFC 5280 section 4.1), each as its object identifier and whether it is critical. */
function extensions(certificate) {
  const der = certificate.raw;
  const [tbs] = children(der, value(der, 0));
  const field = children(der, tbs).find((item) => item.tag === 0xa3);
  if (field === undefined) return [];
  const [list] = children(der, field);
  return children(der, list).map((extension) => {
    const [id, second] = children(der, extension);
    return [objectIdentifier(der.subarray(id.start, id.end)), second.tag === 0x01 && der[second.start] !== 0];
  }).sort(([left], [right]) => left.localeCompare(right));
}

test("the registry TLS target fails and names the file when the authority file holds no certificate", { timeout: LIMIT_MS }, (t) => {
  const root = mkdtempSync(join(tmpdir(), "e2e-registry-tls-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  // An authority file that exists and is empty. The target keeps an existing ca.pem and parses it, so the parse judges the empty file
  // of the test as it judges any file of the folder.
  const folder = join(root, "config", "soksak-check-registry-tls");
  mkdirSync(folder, { recursive: true });
  copyFileSync(join(FIXTURES, "empty.pem"), join(folder, "ca.pem"));
  const run = spawnSync("make", ["--no-print-directory", "create-test-certificates"], {
    cwd: ROOT, encoding: "utf8", env: { ...process.env, SOKSAK_CONFIG_ROOT: join(root, "config") },
  });
  assert.notEqual(run.status, 0, `make create-test-certificates accepted an empty certificate: ${run.stdout}`);
  assert.match(run.stderr, new RegExp(`${RegExp.escape(join(folder, "ca.pem"))} holds no certificate`));
});

test("the registry TLS target writes an authority and a server certificate of 127.0.0.1 that hold only the extensions that it declares", { timeout: LIMIT_MS }, (t) => {
  const root = mkdtempSync(join(tmpdir(), "e2e-registry-tls-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const run = spawnSync("make", ["--no-print-directory", "create-test-certificates"], {
    cwd: ROOT, encoding: "utf8", env: { ...process.env, SOKSAK_CONFIG_ROOT: join(root, "config") },
  });
  assert.equal(run.status, 0, run.stderr);
  const folder = join(root, "config", "soksak-check-registry-tls");
  assert.equal(run.stdout.trim().split(/\r?\n/).at(-1), folder);
  assert.deepEqual(readdirSync(folder).sort(), ["ca-key.pem", "ca.pem", "server-key.pem", "server.pem"]);
  const read = (name) => readFileSync(join(folder, name));

  const authority = new X509Certificate(read("ca.pem"));
  assert.equal(authority.subject, "CN=soksak check registry authority");
  assert.equal(authority.issuer, authority.subject);
  assert.equal(authority.ca, true);
  assert.ok(authority.verify(authority.publicKey), "the authority certificate is not signed by its own key");
  assert.equal(authority.validToDate - authority.validFromDate, 3650 * DAY_MS);
  // basicConstraints critical CA:TRUE and keyUsage critical keyCertSign, cRLSign.
  assert.deepEqual(extensions(authority), [["2.5.29.15", true], ["2.5.29.19", true]]);

  const server = new X509Certificate(read("server.pem"));
  assert.equal(server.subject, "CN=127.0.0.1");
  assert.equal(server.issuer, authority.subject);
  assert.equal(server.ca, false);
  assert.ok(server.verify(authority.publicKey), "the server certificate is not signed by the authority");
  assert.equal(server.validToDate - server.validFromDate, 3650 * DAY_MS);
  assert.equal(server.subjectAltName, "IP Address:127.0.0.1");
  assert.deepEqual(server.keyUsage, ["1.3.6.1.5.5.7.3.1"]);
  // basicConstraints CA:FALSE, subjectAltName and extendedKeyUsage serverAuth, none of them critical.
  assert.deepEqual(extensions(server), [["2.5.29.17", false], ["2.5.29.19", false], ["2.5.29.37", false]]);

  for (const [certificate, name] of [[authority, "ca-key.pem"], [server, "server-key.pem"]]) {
    const key = createPrivateKey(read(name));
    assert.equal(key.asymmetricKeyType, "rsa");
    assert.equal(key.asymmetricKeyDetails.modulusLength, 2048);
    assert.ok(certificate.checkPrivateKey(key), `${name} is not the key of its certificate`);
  }
});
