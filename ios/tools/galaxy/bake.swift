// Makes App/Resources/stars.bin: the brightest single stars of the galaxy in the launch video, small enough for a phone.
// swiftc -O tools/galaxy/bake.swift -o /tmp/bake && /tmp/bake tools/galaxy App/Resources/stars.bin
import Foundation
import Metal
let here = URL(filePath: CommandLine.arguments[1]), to = URL(filePath: CommandLine.arguments[2]), part = 0.07
let gpu = MTLCreateSystemDefaultDevice()!, queue = gpu.makeCommandQueue()!
let lib = try! gpu.makeLibrary(source: ["space", "galaxy"].map { try! String(contentsOf: here.appending(path: "\($0).metal"), encoding: .utf8) }.joined(separator: "\n"), options: nil)
struct Rand { var s: UInt64; mutating func next() -> Double { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return Double(s % 1_000_003) / 1_000_003 } }
func mix(_ a: Double, _ b: Double, _ k: Double) -> Double { a + (b - a) * k }
func gauss(_ r: inout Rand) -> Double { (-2 * log(max(r.next(), 1e-7))).squareRoot() * cos(6.2831853 * r.next()) }
struct Star { var x: Double, y: Double, z: Double, r: UInt8, g: UInt8, b: UInt8, power: Double }

let n = 1024, reach = 132.0
let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba16Float, width: n, height: n, mipmapped: false); d.usage = [.shaderRead, .shaderWrite]; d.storageMode = .shared
let map = gpu.makeTexture(descriptor: d)!, p = try! gpu.makeComputePipelineState(function: lib.makeFunction(name: "map_make")!), b = queue.makeCommandBuffer()!, e = b.makeComputeCommandEncoder()!
e.setComputePipelineState(p); e.setTexture(map, index: 0); e.dispatchThreads(MTLSize(width: n, height: n, depth: 1), threadsPerThreadgroup: MTLSize(width: 32, height: 16, depth: 1)); e.endEncoding(); b.commit(); b.waitUntilCompleted()
var px = [Float16](repeating: 0, count: n * n * 4); map.getBytes(&px, bytesPerRow: n * 8, from: MTLRegionMake2D(0, 0, n, n), mipmapLevel: 0)
var sums = [[Float]](repeating: [Float](repeating: 0, count: n * n), count: 3); for c in 0..<3 { var s = 0.0; for i in 0..<n * n { s += Double(px[i * 4 + c]); sums[c][i] = Float(s) } }
var r = Rand(s: 5511223344667788), all: [Star] = [], kind: [Star] = []
func from(_ c: Int) -> (Double, Double) { let want = Float(r.next()) * sums[c][n * n - 1]; var a = 0, b = n * n - 1; while a < b { let m = (a + b) / 2; if sums[c][m] < want { a = m + 1 } else { b = m } }; return (((Double(a % n) + r.next()) / Double(n) * 2 - 1) * reach, ((Double(a / n) + r.next()) / Double(n) * 2 - 1) * reach) }
func add(_ x: Double, _ y: Double, _ z: Double, _ a: (Double, Double, Double), _ b: (Double, Double, Double), _ base: Double, _ top: Double) { let k = r.next(), p = min(top, base * pow(max(r.next(), 1e-5), -0.80)); kind.append(Star(x: x, y: y, z: z, r: UInt8(mix(a.0, b.0, k)), g: UInt8(mix(a.1, b.1, k)), b: UInt8(mix(a.2, b.2, k)), power: p)) }
func done() { kind.sort { $0.power > $1.power }; all += kind.prefix(Int(Double(kind.count) * part)); kind = [] }
for _ in 0..<820_000 { let (x, z) = from(0), red = r.next() < 0.05; add(x, gauss(&r) * 0.75, z, red ? (255, 128, 92) : (118, 164, 255), red ? (255, 176, 120) : (214, 228, 255), 0.050, 9) }; done()
for _ in 0..<620_000 { let (x, z) = from(1); add(x, gauss(&r) * 1.6, z, (255, 190, 128), (255, 232, 204), 0.036, 3.5) }; done()
for _ in 0..<70_000 { let (x, z) = from(2); add(x, gauss(&r) * 0.6, z, (255, 84, 120), (255, 160, 176), 0.075, 6) }; done()
for _ in 0..<280_000 { let d = -2.5 * log(max(r.next() * r.next() * r.next(), 1e-9)), up = r.next() * 2 - 1, q = r.next() * 6.2831853, f = (1 - up * up).squareRoot(); add(d * f * cos(q), d * up * 0.66, d * f * sin(q), (255, 168, 92), (255, 226, 184), 0.026, 3) }; done()
for _ in 0..<30_000 { let d = 12 + 90 * pow(r.next(), 1.6), up = r.next() * 2 - 1, q = r.next() * 6.2831853, f = (1 - up * up).squareRoot(); add(d * f * cos(q), d * up * 0.8, d * f * sin(q), (255, 200, 150), (230, 236, 255), 0.05, 2) }; done()
// Mixed, so a phone that needs less work can draw only the first part of them.
for i in stride(from: all.count - 1, to: 0, by: -1) { all.swapAt(i, Int(r.next() * Double(i + 1))) }
var out = Data(capacity: all.count * 12)
for s in all { for v in [s.x, s.y, s.z, s.power] { withUnsafeBytes(of: Float16(v)) { out.append(contentsOf: $0) } }; out.append(contentsOf: [s.r, s.g, s.b, 255]) }
try! out.write(to: to); print(all.count, "stars,", out.count / 1024, "KB")
