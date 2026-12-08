// A self-signed certificate of the loopback address for the HTTPS tests of the scripts, made with node alone: a plain Windows has
// no openssl, and the crypto module of node makes the key and the signature but no certificate. The certificate is the DER
// structure of RFC 5280 that this file writes: version 3, a random serial, the issuer and subject CN=127.0.0.1, a validity of one
// day from a minute before now, the public key of a P-256 key pair, the critical basic constraints CA:TRUE, so a client can name the
// certificate as its own authority, and the subject alternative name IP:127.0.0.1, signed with ECDSA and SHA-256.
import { X509Certificate, generateKeyPairSync, randomBytes, sign } from "node:crypto";

/** The DER encoding of a value of the tag with the content bytes. */
function der(tag, content) {
  const length = content.length;
  if (length < 0x80) return Buffer.concat([Buffer.from([tag, length]), content]);
  const bytes = [];
  for (let rest = length; rest > 0; rest >>= 8) bytes.unshift(rest & 0xff);
  return Buffer.concat([Buffer.from([tag, 0x80 | bytes.length, ...bytes]), content]);
}

const sequence = (...items) => der(0x30, Buffer.concat(items));

/** The DER object identifier of the dotted text. */
function oid(text) {
  const [first, second, ...rest] = text.split(".").map(Number);
  const bytes = [40 * first + second];
  for (const part of rest) {
    const groups = [part & 0x7f];
    for (let value = part >> 7; value > 0; value >>= 7) groups.unshift(0x80 | (value & 0x7f));
    bytes.push(...groups);
  }
  return der(0x06, Buffer.from(bytes));
}

/** The UTCTime of the date, YYMMDDHHMMSSZ. */
function utcTime(date) {
  const text = date.toISOString().replace(/[-:T]/g, "").slice(2, 14) + "Z";
  return der(0x17, Buffer.from(text, "ascii"));
}

/** A certificate and its key in PEM for the TLS server of a test at 127.0.0.1, valid for one day. */
export function selfSignedCertificate() {
  const { publicKey, privateKey } = generateKeyPairSync("ec", { namedCurve: "prime256v1" });
  const algorithm = sequence(oid("1.2.840.10045.4.3.2"));
  const name = sequence(der(0x31, sequence(oid("2.5.4.3"), der(0x0c, Buffer.from("127.0.0.1", "ascii")))));
  const now = Date.now();
  // A positive serial: the first byte has no high bit.
  const serial = randomBytes(16);
  serial[0] = (serial[0] & 0x7f) | 0x01;
  const basicConstraints = sequence(oid("2.5.29.19"), der(0x01, Buffer.from([0xff])), der(0x04, sequence(der(0x01, Buffer.from([0xff])))));
  const alternativeName = sequence(oid("2.5.29.17"), der(0x04, sequence(der(0x87, Buffer.from([127, 0, 0, 1])))));
  const tbs = sequence(
    der(0xa0, der(0x02, Buffer.from([2]))),
    der(0x02, serial),
    algorithm,
    name,
    sequence(utcTime(new Date(now - 60_000)), utcTime(new Date(now + 86_400_000))),
    name,
    publicKey.export({ type: "spki", format: "der" }),
    der(0xa3, sequence(basicConstraints, alternativeName)),
  );
  const signature = sign("sha256", tbs, privateKey);
  const certificate = sequence(tbs, algorithm, der(0x03, Buffer.concat([Buffer.from([0]), signature])));
  const lines = certificate.toString("base64").match(/.{1,64}/g).join("\n");
  const cert = `-----BEGIN CERTIFICATE-----\n${lines}\n-----END CERTIFICATE-----\n`;
  // The parse fails on a structure that node does not read as a certificate, and the check fails on a wrong signature.
  if (!new X509Certificate(cert).verify(publicKey)) throw new Error("the self-signed certificate does not verify with its key");
  return { cert, key: privateKey.export({ type: "pkcs8", format: "pem" }) };
}
