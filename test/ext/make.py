"""Packs test/ext/hello the way the Chrome Web Store does, with a fresh key: hello.crx (version 1.0), hello2.crx (1.1) and hello.id.
Uses only openssl and Python, so Aphelion's own reader is checked against something else. The key is thrown away."""
import hashlib, io, json, os, pathlib, re, struct, subprocess, tempfile, zipfile
here = pathlib.Path(__file__).parent
var = lambda n: bytes([n]) if n < 128 else bytes([n & 127 | 128]) + var(n >> 7)
field = lambda k, b: var(k << 3 | 2) + var(len(b)) + b
with tempfile.TemporaryDirectory() as d:
    key = os.path.join(d, 'k.pem')
    ssl = lambda *a, i=None: subprocess.run(['openssl', *a], input=i, capture_output=True, check=True).stdout
    ssl('genpkey', '-algorithm', 'RSA', '-pkeyopt', 'rsa_keygen_bits:2048', '-out', key)
    public = ssl('pkey', '-in', key, '-pubout', '-outform', 'DER')
    name = hashlib.sha256(public).digest()[:16]
    for out, version in (('hello.crx', '1.0'), ('hello2.crx', '1.1')):
        z = io.BytesIO()
        with zipfile.ZipFile(z, 'w', zipfile.ZIP_DEFLATED) as f:
            for p in sorted((here / 'hello').rglob('*')):
                if p.is_file() and not p.name.startswith('.'):
                    b = p.read_bytes()
                    if p.name == 'manifest.json': b = b.replace(b'"version": "1.0"', b'"version": "%s"' % version.encode())
                    f.writestr(str(p.relative_to(here / 'hello')), b, zipfile.ZIP_STORED if p.suffix == '.png' else zipfile.ZIP_DEFLATED)
        signed, z = field(1, name), z.getvalue()
        sign = ssl('dgst', '-sha256', '-sign', key, i=b'CRX3 SignedData\0' + struct.pack('<I', len(signed)) + signed + z)
        head = field(2, field(1, public) + field(2, sign)) + field(10000, signed)
        (here / out).write_bytes(b'Cr24' + struct.pack('<II', 3, len(head)) + head + z)
    (here / 'hello.id').write_text(''.join(chr(97 + int(c, 16)) for c in name.hex()))
print((here / 'hello.id').read_text())
