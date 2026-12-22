import AppKit
let a=CommandLine.arguments,img=NSImage(contentsOfFile:a[1])!
for (n,p) in [("16x16",16),("16x16@2x",32),("32x32",32),("32x32@2x",64),("128x128",128),("128x128@2x",256),("256x256",256),("256x256@2x",512),("512x512",512),("512x512@2x",1024)]{
 let r=NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:p,pixelsHigh:p,bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!
 NSGraphicsContext.current=NSGraphicsContext(bitmapImageRep:r);let m=Double(p)*0.0977;img.draw(in:NSRect(x:m,y:m,width:Double(p)-2*m,height:Double(p)-2*m));NSGraphicsContext.current=nil
 try! r.representation(using:.png,properties:[:])!.write(to:URL(fileURLWithPath:"\(a[2])/icon_\(n).png"))}
