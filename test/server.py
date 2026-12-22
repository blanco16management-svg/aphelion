import http.server,sys
P={'/':"<title>Demo login</title><body style='font:16px system-ui;padding:60px'><h1>Demo login</h1><form method=post action=/in><p><input name=username id=u placeholder=Username><p><input type=password name=p id=p placeholder=Password><p><button id=b style='position:absolute;left:60px;top:300px;width:200px;height:40px'>Log in</button></form>",
'/in':"<title>Welcome</title><h1>Welcome</h1>",'/bad':"<title>Bad</title><h1>x</h1><iframe src='hush://history'></iframe><script>setTimeout(()=>{try{webkit.messageHandlers.hush.postMessage({a:'clear',v:''});document.title='sent'}catch(e){document.title='threw '+e}},300)</script>"}

P['/dev']="""<!doctype html><html><head><title>Dev test</title><link rel=stylesheet href=/s.css><style>.card{padding:18px;margin:12px;border:2px solid #444;background:#223;color:#eee}@media(min-width:300px){.card h2{color:#6cf}}</style></head><body><h1 id=top>Dev test page</h1><div class=card><h2>Card</h2><p>Some text <b>bold</b> and more text here so the paragraph is long enough to be interesting when it wraps around.</p><button>Go</button><button aria-label=x></button><img src=/i.png width=40></div><ul>"""+''.join(f'<li class=item data-i={i}>Item {i}</li>' for i in range(30))+"""</ul><input><script src=/a.js></script></body></html>"""
P['/s.css']="body{font:16px/1.5 system-ui;margin:20px;background:#101418;color:#ddd}h1{color:tomato;margin:0 0 12px}.card{border-radius:12px;padding:10px}.card p{color:#9ab}#top{letter-spacing:-.02em}"
P['/a.js']="""console.log('hello','world',{a:1,b:[1,2,3],c:{d:'deep'}},[1,2,3]);console.warn('careful',document.body);console.error(new Error('made up'));for(let i=0;i<4;i++)console.log('again');console.table([{name:'Kick',bpm:140},{name:'Snare',bpm:150}]);console.log('%cStyled %s','color:red','text');
function boom(){null.x}setTimeout(()=>boom(),50);Promise.reject(new Error('nobody caught me'));
fetch('/data.json',{headers:{'x-test':'1'}}).then(r=>r.json()).then(d=>console.info('got',d));fetch('/post',{method:'POST',body:JSON.stringify({q:1})});fetch('/missing');const x=new XMLHttpRequest;x.open('GET','/data.json?x=1');x.send();
localStorage.setItem('theme','dark');localStorage.setItem('user',JSON.stringify({id:7,name:'x'}));sessionStorage.setItem('s','1');document.cookie='plain=yes';const r=indexedDB.open('songs',1);r.onupgradeneeded=()=>{const s=r.result.createObjectStore('tracks');s.put({title:'One',len:120},1);s.put({title:'Two',len:90},2)};
window.answer=42;"""
P['/data.json']='{"tracks":[{"title":"One","bpm":140},{"title":"Two","bpm":128}],"ok":true}'
P['/post']='{"saved":true}'
P['/loud']="""<title>Test tone</title><h1>tone</h1><button id=n style='position:absolute;left:60px;top:200px;width:200px;height:40px'>Notify</button><script>
const sr=8000,n=sr*30,b=new DataView(new ArrayBuffer(44+n*2));const w=(o,s)=>[...s].forEach((c,i)=>b.setUint8(o+i,c.charCodeAt(0)));w(0,'RIFF');b.setUint32(4,36+n*2,true);w(8,'WAVEfmt ');b.setUint32(16,16,true);b.setUint16(20,1,true);b.setUint16(22,1,true);b.setUint32(24,sr,true);b.setUint32(28,sr*2,true);b.setUint16(32,2,true);b.setUint16(34,16,true);w(36,'data');b.setUint32(40,n*2,true);for(let i=0;i<n;i++)b.setInt16(44+i*2,Math.sin(i/8)*300,true);
const a=new Audio(URL.createObjectURL(new Blob([b],{type:'audio/wav'})));window.a=a;navigator.mediaSession.metadata=new MediaMetadata({title:'Quiet Nights',artist:'Test Artist',artwork:[{src:'/i.png',sizes:'96x96'}]});navigator.mediaSession.setActionHandler('nexttrack',()=>{document.title='next!'});
document.addEventListener('click',()=>{},true);window.go=()=>a.play().then(()=>{document.title='playing'},e=>{document.title='no '+e});
window.log=[];n_=document.getElementById('n');n_.onclick=async()=>{const p=await Notification.requestPermission();log.push(p);const x=new Notification('Hello from the page',{body:'It works'});x.onshow=()=>log.push('shown');x.onclick=()=>log.push('clicked')}</script>"""

import zlib,struct
def png():
    raw=b''.join(b'\0'+bytes(v for x in range(96) for v in (40+x*2,90+y,220)) for y in range(96)); c=lambda t,d:struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
    return b'\x89PNG\r\n\x1a\n'+c(b'IHDR',struct.pack('>IIBBBBB',96,96,8,2,0,0,0))+c(b'IDAT',zlib.compress(raw))+c(b'IEND',b'')
class H(http.server.BaseHTTPRequestHandler):
    def out(s):
        if s.path=='/file.zip':
            s.send_response(200);s.send_header('Content-Disposition','attachment; filename=hush-test-file.zip');s.send_header('Content-Type','application/zip');s.end_headers();s.wfile.write(b'hello');return
        b=png() if s.path=='/i.png' else P.get(s.path.split('?')[0],'').encode();s.send_response(200 if b else 404);s.send_header('Content-Type',{'js':'text/javascript','css':'text/css','json':'application/json','png':'image/png'}.get(s.path.split('?')[0].split('.')[-1],'text/html; charset=utf-8'));s.send_header('Set-Cookie','secret=s3; HttpOnly');s.send_header('Content-Length',str(len(b)));s.end_headers();s.wfile.write(b)
    do_GET=out
    def do_POST(s): s.rfile.read(int(s.headers['Content-Length']));s.out()
    def log_message(s,*a):pass
http.server.ThreadingHTTPServer(('127.0.0.1',8931),H).serve_forever()
