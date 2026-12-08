// The TLS certificates of the registry window check, which make create-test-certificates writes (docs/operations/examples.md#end-to-end-run):
// a certificate authority owned by the check and a server certificate of 127.0.0.1 that it signs, in the folder
// soksak-check-registry-tls of the root that the first argument names. The program uses the standard library alone, so the target
// needs no shell and no openssl. Each certificate holds only the extensions that this file declares. An existing ca.pem is not
// replaced. Each certificate, also an existing one, is parsed before the program ends, and a folder whose certificate does not parse
// is removed and the program fails, so a later run creates it again. The program prints the folder.
//
// Usage: go run . <root>
package main

import (
	"crypto/rand"
	"crypto/rsa"
	"crypto/x509"
	"crypto/x509/pkix"
	"encoding/asn1"
	"encoding/pem"
	"errors"
	"fmt"
	"io/fs"
	"math/big"
	"net"
	"os"
	"path/filepath"
	"time"
)

// validity is the time from the creation of a certificate to its end, 3650 days.
const validity = 3650 * 24 * time.Hour

// basicConstraints is the extension that names whether a certificate is an authority. It is declared here and not through
// BasicConstraintsValid of the template, because crypto/x509 then marks it critical in every certificate and adds a subject key
// identifier to every authority, and the server certificate declares it without critical.
func basicConstraints(authority bool, critical bool) pkix.Extension {
	type constraints struct {
		IsCA bool `asn1:"optional"`
	}
	value, err := asn1.Marshal(constraints{IsCA: authority})
	if err != nil {
		panic(err)
	}
	return pkix.Extension{Id: asn1.ObjectIdentifier{2, 5, 29, 19}, Critical: critical, Value: value}
}

// serial is a random positive serial number of 127 bits.
func serial() (*big.Int, error) {
	return rand.Int(rand.Reader, new(big.Int).Lsh(big.NewInt(1), 127))
}

// writePEM writes the DER bytes as one PEM block of the type, with the permission.
func writePEM(path, kind string, der []byte, permission fs.FileMode) error {
	return os.WriteFile(path, pem.EncodeToMemory(&pem.Block{Type: kind, Bytes: der}), permission)
}

// create writes the authority and the server certificate with their keys into the folder.
func create(folder string) error {
	if err := os.MkdirAll(folder, 0o755); err != nil {
		return err
	}
	now := time.Now()
	authorityKey, err := rsa.GenerateKey(rand.Reader, 2048)
	if err != nil {
		return err
	}
	authoritySerial, err := serial()
	if err != nil {
		return err
	}
	authorityTemplate := &x509.Certificate{
		SerialNumber:    authoritySerial,
		Subject:         pkix.Name{CommonName: "soksak check registry authority"},
		NotBefore:       now,
		NotAfter:        now.Add(validity),
		KeyUsage:        x509.KeyUsageCertSign | x509.KeyUsageCRLSign,
		ExtraExtensions: []pkix.Extension{basicConstraints(true, true)},
	}
	authorityDER, err := x509.CreateCertificate(rand.Reader, authorityTemplate, authorityTemplate, &authorityKey.PublicKey, authorityKey)
	if err != nil {
		return err
	}
	authority, err := x509.ParseCertificate(authorityDER)
	if err != nil {
		return err
	}
	serverKey, err := rsa.GenerateKey(rand.Reader, 2048)
	if err != nil {
		return err
	}
	serverSerial, err := serial()
	if err != nil {
		return err
	}
	serverTemplate := &x509.Certificate{
		SerialNumber:    serverSerial,
		Subject:         pkix.Name{CommonName: "127.0.0.1"},
		NotBefore:       now,
		NotAfter:        now.Add(validity),
		IPAddresses:     []net.IP{net.IPv4(127, 0, 0, 1).To4()},
		ExtKeyUsage:     []x509.ExtKeyUsage{x509.ExtKeyUsageServerAuth},
		ExtraExtensions: []pkix.Extension{basicConstraints(false, false)},
	}
	serverDER, err := x509.CreateCertificate(rand.Reader, serverTemplate, authority, &serverKey.PublicKey, authorityKey)
	if err != nil {
		return err
	}
	for _, file := range []struct {
		name string
		key  *rsa.PrivateKey
		der  []byte
	}{{"ca", authorityKey, authorityDER}, {"server", serverKey, serverDER}} {
		key, err := x509.MarshalPKCS8PrivateKey(file.key)
		if err != nil {
			return err
		}
		if err := writePEM(filepath.Join(folder, file.name+"-key.pem"), "PRIVATE KEY", key, 0o600); err != nil {
			return err
		}
		if err := writePEM(filepath.Join(folder, file.name+".pem"), "CERTIFICATE", file.der, 0o644); err != nil {
			return err
		}
	}
	return nil
}

// parse reports why the file holds no certificate, or nil when it holds one.
func parse(path string) error {
	data, err := os.ReadFile(path)
	if err != nil {
		return err
	}
	block, _ := pem.Decode(data)
	if block == nil || block.Type != "CERTIFICATE" {
		return errors.New("no PEM block of a certificate")
	}
	_, err = x509.ParseCertificate(block.Bytes)
	return err
}

func main() {
	if len(os.Args) != 2 || os.Args[1] == "" {
		fmt.Fprintln(os.Stderr, "create-test-certificates needs TMPDIR or SOKSAK_CONFIG_ROOT")
		os.Exit(2)
	}
	folder := filepath.Join(os.Args[1], "soksak-check-registry-tls")
	authority := filepath.Join(folder, "ca.pem")
	if _, err := os.Stat(authority); errors.Is(err, fs.ErrNotExist) {
		if err := create(folder); err != nil {
			fmt.Fprintf(os.Stderr, "create-test-certificates: %v\n", err)
		}
	}
	for _, path := range []string{authority, filepath.Join(folder, "server.pem")} {
		if err := parse(path); err != nil {
			fmt.Fprintf(os.Stderr, "%s holds no certificate: %v\n", path, err)
			if err := os.RemoveAll(folder); err != nil {
				fmt.Fprintf(os.Stderr, "create-test-certificates: %v\n", err)
			}
			os.Exit(1)
		}
	}
	fmt.Println(folder)
}
