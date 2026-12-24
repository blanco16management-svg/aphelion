# Talks to Aphelion the way an AI agent does, and checks the answers. Needs the internet.
# python test/agent.py target/release/aphelion.exe
import json, os, queue, subprocess, sys, tempfile, threading, time

V, CAN = 'io.modelcontextprotocol/protocolVersion', 'io.modelcontextprotocol/clientCapabilities'


class Agent:
    def __init__(self, exe, data):
        env = dict(os.environ, APHELION_DATA=data)
        self.p = subprocess.Popen([exe, '--mcp'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=env)
        self.heard, self.n = queue.Queue(), 0
        threading.Thread(target=lambda: [self.heard.put(json.loads(l)) for l in self.p.stdout], daemon=True).start()

    def send(self, m):
        self.p.stdin.write((json.dumps({'jsonrpc': '2.0', **m}) + '\n').encode())
        self.p.stdin.flush()

    def begin(self, method, params):
        self.n += 1
        self.send({'id': self.n, 'method': method, 'params': params})
        return self.n

    def ask(self, method, params=None):
        n = self.begin(method, params or {})
        r = self.heard.get(timeout=40)
        assert r['id'] == n, r
        return r

    def tool(self, name, **a):
        t = time.time()
        r = self.ask('tools/call', {'name': name, 'arguments': a})['result']
        text = r['content'][0]['text']
        print(f'{time.time() - t:6.2f} s  {name} {json.dumps(a)[:90]}  {len(text)} letters')
        return text, r['isError']


a = Agent(os.path.abspath(sys.argv[1]), tempfile.mkdtemp(prefix='aphelion-agent-'))
# The way of before: a greeting first.
assert a.ask('initialize', {'protocolVersion': '2025-06-18', 'capabilities': {}, 'clientInfo': {'name': 'test', 'version': '1'}})['result']['protocolVersion'] == '2025-06-18'
a.send({'method': 'notifications/initialized'})
assert [t['name'] for t in a.ask('tools/list')['result']['tools']] == ['read', 'search']
# The way of today: every request says what it speaks.
now = {'_meta': {V: '2026-07-28', CAN: {}}}
assert a.ask('server/discover', now)['result']['supportedVersions'] == ['2026-07-28']
assert a.ask('tools/list', {'_meta': {V: '2030-01-01', CAN: {}}})['error']['code'] == -32022
r = a.ask('tools/call', {**now, 'name': 'read', 'arguments': {'urls': ['https://example.com']}})['result']
assert r['resultType'] == 'complete' and 'Example Domain' in r['content'][0]['text']

text, bad = a.tool('search', query='aphelion astronomy', read=2)
assert not bad and 'https://' in text and text.count('\n---\n') == 2, text[:500]
text, bad = a.tool('read', urls=['https://en.wikipedia.org/wiki/Apsis', 'https://doc.rust-lang.org/book/', 'https://example.org', 'https://www.iana.org/help/example-domains'])
assert not bad and text.count('\n---\n') == 3 and text.index('Apsis') < text.index('Example Domain')
whole, _ = a.tool('read', urls=['https://en.wikipedia.org/wiki/Apsis'], max=60000)
part, _ = a.tool('read', urls=['https://en.wikipedia.org/wiki/Apsis'], find='when is Earth closest to the Sun', max=2000)
assert len(part) < 3000 < len(whole) and 'January' in part
# Never this computer or its network, by whatever name.
for u in ['http://localhost/', 'http://192.168.1.1/', 'http://[::1]/', 'http://127.0.0.1.nip.io/', 'file:///C:/Windows/win.ini']:
    text, bad = a.tool('read', urls=[u])
    assert bad, text
# Whoever takes back a question gets no answer to it.
gone = a.begin('tools/call', {'name': 'read', 'arguments': {'urls': ['https://www.wikipedia.org/']}})
a.send({'method': 'notifications/cancelled', 'params': {'requestId': gone}})
time.sleep(5)
assert 'result' in a.ask('ping')
# When the agent leaves, so does Aphelion.
a.p.stdin.close()
assert a.p.wait(10) == 0
print('all good')
