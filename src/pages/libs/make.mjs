// Makes show.js, the three libraries that Aphelion Wrapped and the album stand on, from what their makers publish.
// Only what they use is in it, and nothing is changed except that it is smaller. To make it again:
//   mkdir /tmp/libs && cd /tmp/libs && npm install --ignore-scripts three@0.188.0 animejs@5.1.0 number-flow@0.6.2 esbuild@0.28.2 && node node_modules/esbuild/install.js
//   node <here>/make.mjs /tmp/libs
import { createRequire } from 'node:module';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
const at = process.argv[2], here = dirname(fileURLToPath(import.meta.url)), { build } = createRequire(join(at, 'x.js'))('esbuild');
const THREE = `WebGLRenderer Scene PerspectiveCamera OrthographicCamera Group Mesh Points BufferGeometry InstancedBufferGeometry BufferAttribute InstancedBufferAttribute Float32BufferAttribute
BoxGeometry PlaneGeometry ExtrudeGeometry Shape RawShaderMaterial ShaderMaterial MeshPhysicalMaterial CanvasTexture PMREMGenerator WebGLRenderTarget Vector2 Vector3 Vector4 Matrix4 Color Raycaster DirectionalLight
GLSL3 HalfFloatType RGBAFormat LinearFilter LinearMipmapLinearFilter RepeatWrapping SRGBColorSpace LinearSRGBColorSpace NoColorSpace NoToneMapping CustomBlending NoBlending OneFactor ZeroFactor OneMinusSrcAlphaFactor AddEquation DoubleSide`.split(/\s+/).join(',');
// The programs for the graphics chip are text to esbuild, so their comments and spaces are taken out here.
const small = { name: 'glsl', setup: b => b.onLoad({ filter: /\.glsl\.js$/ }, a => ({ contents: readFileSync(a.path, 'utf8').replace(/\/\*[\s\S]*?\*\//g, m => m.includes('glsl') ? m : '').replace(/^\s*\/\/.*$/gm, '').replace(/[ \t]+\/\/[^\n`]*$/gm, '').replace(/^[ \t]+/gm, '').replace(/\n{2,}/g, '\n') })) };
const r = await build({ stdin: { contents: `export {${THREE}} from 'three/src/Three.js';export {animate,createTimeline} from 'animejs';export {default as NumberFlow} from 'number-flow';`, resolveDir: at }, bundle: true, minify: true, format: 'iife', globalName: 'SHOW', target: ['es2022', 'safari16'], legalComments: 'none', write: false, plugins: [small], define: { 'process.env.NODE_ENV': '"production"' } });
const of = n => JSON.parse(readFileSync(join(at, 'node_modules', n, 'package.json'))).version;
writeFileSync(join(here, 'show.js'), `/*! three.js ${of('three')}, copyright 2010-2026 three.js authors, and anime.js ${of('animejs')}, copyright 2025 Julian Garnier, and NumberFlow ${of('number-flow')}, copyright 2024 Maxwell Barvian. All under the MIT License, see LICENSES.txt */\n` + r.outputFiles[0].text.replaceAll('</script', '<\\/script'));
writeFileSync(join(here, 'LICENSES.txt'), ['three', 'animejs', 'number-flow'].map(n => `${n} ${of(n)}\n\n` + readFileSync(join(at, 'node_modules', n, n === 'three' ? 'LICENSE' : 'LICENSE.md'), 'utf8').trim()).join('\n\n----\n\n') + '\n');
