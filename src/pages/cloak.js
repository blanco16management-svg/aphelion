// Through Tor every computer should look the same, so what tells one from another isn't there at all. This runs before a page's own
// scripts, in every frame, and on Windows also in the scripts a page writes itself and runs in the background. What the engine can
// switch off by itself is switched off there (mac/tor.rs, pc/web.rs). This is for the rest.
{const N=(globalThis.Navigator||globalThis.WorkerNavigator)?.prototype,S=globalThis.StorageManager?.prototype,gone=(o,l)=>{if(o)for(const k of l.split(' '))try{delete o[k]}catch{}},
says=(o,k,v)=>{const d=o&&Object.getOwnPropertyDescriptor(o,k);if(d?.get&&d.configurable)Object.defineProperty(o,k,{...d,get:new Proxy(d.get,{apply(t,s,a){Reflect.apply(t,s,a);return v}})})};
// The battery, the network, the keys on this keyboard, what is plugged in, voices, fonts, cameras, sensors and saved keys.
gone(N,'getBattery connection keyboard gpu hid usb serial bluetooth getGamepads webkitGetGamepads mediaDevices getUserMedia webkitGetUserMedia credentials xr getInstalledRelatedApps presentation userAgentData deviceMemory virtualKeyboard devicePosture ink');
gone(globalThis,'queryLocalFonts speechSynthesis SpeechSynthesisUtterance SpeechSynthesisEvent webkitSpeechRecognition SpeechRecognition PublicKeyCredential PaymentRequest ApplePaySession IdleDetector getScreenDetails GamepadEvent DeviceMotionEvent DeviceOrientationEvent Accelerometer Gyroscope LinearAccelerationSensor GravitySensor AbsoluteOrientationSensor RelativeOrientationSensor AmbientLightSensor Magnetometer BarcodeDetector');
gone(globalThis.Performance?.prototype,'memory');gone(globalThis.performance,'memory');
// One language and one time for everyone. Mostly the engine says so already.
if(globalThis.navigator&&navigator.language!=='en-US'){says(N,'language','en-US');says(N,'languages',Object.freeze(['en-US','en']))}
// The name of the graphics chip, and how it draws. The engine only leaves 3D out of what is on the page, not out of drawings nobody sees.
for(const C of[globalThis.HTMLCanvasElement,globalThis.OffscreenCanvas]){const p=C?.prototype,d=p&&Object.getOwnPropertyDescriptor(p,'getContext');if(d)Object.defineProperty(p,'getContext',{...d,value:new Proxy(d.value,{apply(t,s,a){const k=String(a[0]);return/gl|gpu/i.test(k)?null:Reflect.apply(t,s,[k,...a.slice(1)])}})})}
// How much room there is on this disk.
const e=S?.estimate;if(e)Object.defineProperty(S,'estimate',{...Object.getOwnPropertyDescriptor(S,'estimate'),value:new Proxy(e,{apply:(t,s,a)=>Reflect.apply(t,s,a).then(r=>({usage:r.usage,quota:1e10}))})})}
