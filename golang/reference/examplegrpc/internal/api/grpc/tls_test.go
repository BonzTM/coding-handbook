package grpc_test

import (
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/tls"
	"crypto/x509"
	"crypto/x509/pkix"
	"encoding/pem"
	"math/big"
	"os"
	"path/filepath"
	"testing"
	"time"

	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/credentials"
	"google.golang.org/grpc/status"

	widgetv1 "github.com/example/examplegrpc/api/widget/v1"
	grpcapi "github.com/example/examplegrpc/internal/api/grpc"
	"github.com/example/examplegrpc/internal/config"
)

// writeCertificate creates a self-signed certificate for localhost that is also
// its own CA.
func writeCertificate(t *testing.T) config.TLSConfig {
	t.Helper()
	key, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	template := &x509.Certificate{
		SerialNumber: big.NewInt(1), Subject: pkix.Name{CommonName: "localhost"}, DNSNames: []string{"localhost"},
		NotBefore: time.Now().Add(-time.Hour), NotAfter: time.Now().Add(time.Hour),
		KeyUsage: x509.KeyUsageDigitalSignature | x509.KeyUsageCertSign, IsCA: true, BasicConstraintsValid: true,
		ExtKeyUsage: []x509.ExtKeyUsage{x509.ExtKeyUsageServerAuth, x509.ExtKeyUsageClientAuth},
	}
	cert, err := x509.CreateCertificate(rand.Reader, template, template, &key.PublicKey, key)
	if err != nil {
		t.Fatal(err)
	}
	private, err := x509.MarshalPKCS8PrivateKey(key)
	if err != nil {
		t.Fatal(err)
	}
	dir := t.TempDir()
	write := func(name, kind string, der []byte) string {
		path := filepath.Join(dir, name)
		if err := os.WriteFile(path, pem.EncodeToMemory(&pem.Block{Type: kind, Bytes: der}), 0o600); err != nil {
			t.Fatal(err)
		}
		return path
	}
	return config.TLSConfig{CertFile: write("tls.crt", "CERTIFICATE", cert), KeyFile: write("tls.key", "PRIVATE KEY", private)}
}

func TestMutualTLS(t *testing.T) {
	files := writeCertificate(t)
	pair, err := tls.LoadX509KeyPair(files.CertFile, files.KeyFile)
	if err != nil {
		t.Fatal(err)
	}
	roots := x509.NewCertPool()
	roots.AddCert(pair.Leaf)
	files.ClientCAFile = files.CertFile

	for name, tc := range map[string]struct {
		client []tls.Certificate
		want   codes.Code
	}{
		"with a client certificate":    {[]tls.Certificate{pair}, codes.NotFound},
		"without a client certificate": {nil, codes.Unavailable},
	} {
		t.Run(name, func(t *testing.T) {
			creds := credentials.NewTLS(&tls.Config{RootCAs: roots, Certificates: tc.client, ServerName: "localhost", MinVersion: tls.VersionTLS12})
			f := start(t, config.GRPCConfig{TLS: files}, creds, nil)
			_, err := f.client.GetWidget(as(t, "reader"), &widgetv1.GetWidgetRequest{Id: validID})
			if status.Code(err) != tc.want {
				t.Errorf("GetWidget() = %v, want %v", err, tc.want)
			}
		})
	}
}

func TestAMissingCertificateStopsTheStart(t *testing.T) {
	_, _, err := grpcapi.New(config.GRPCConfig{TLS: config.TLSConfig{CertFile: "absent.crt", KeyFile: "absent.key"}}, grpcapi.Deps{})
	if err == nil {
		t.Error("New() accepted a certificate that does not exist")
	}
}
