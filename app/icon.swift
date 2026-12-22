// Draws the app icon from design/icon.svg, and from the sturdier icon-small.svg where it is 32 pixels or less.
//   swift app/icon.swift mac OUT.iconset   the pictures for the Mac's .icns, which build.sh does by itself
//   swift app/icon.swift store OUT         the logos in the package for the Microsoft Store, and the Store's own icon beside it
//   swift app/icon.swift files             app/aphelion.ico, app/aphelion.png and the one in the README. Run it when the logo changes.
import AppKit
let a=CommandLine.arguments,big=NSImage(contentsOfFile:"design/icon.svg")!,small=NSImage(contentsOfFile:"design/icon-small.svg")!
func png(_ p:Int,_ edge:Double=0)->Data{
 let r=NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:p,pixelsHigh:p,bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!
 NSGraphicsContext.current=NSGraphicsContext(bitmapImageRep:r);let m=(Double(p)*edge).rounded();(p>32 ? big:small).draw(in:NSRect(x:m,y:m,width:Double(p)-2*m,height:Double(p)-2*m));NSGraphicsContext.current=nil
 return r.representation(using:.png,properties:[:])!}
if a[1]=="mac"{
 // Icons on a Mac leave a little air around them.
 for (n,p) in [("16x16",16),("16x16@2x",32),("32x32",32),("32x32@2x",64),("128x128",128),("128x128@2x",256),("256x256",256),("256x256@2x",512),("512x512",512),("512x512@2x",1024)]{try! png(p,0.0977).write(to:URL(fileURLWithPath:"\(a[2])/icon_\(n).png"))}
}else if a[1]=="store"{
 // Windows picks the picture whose name fits: its size, the scale of the screen, and "unplated" where nothing is drawn behind it.
 let clear=NSImage(contentsOfFile:"design/icon-clear.svg")!,put={(n:String,d:Data) in try! d.write(to:URL(fileURLWithPath:"\(a[2])/\(n).png"))}
 func tile(_ w:Int,_ h:Int)->Data{
  let r=NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:w,pixelsHigh:h,bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!,e=(Double(min(w,h))*0.86).rounded()
  NSGraphicsContext.current=NSGraphicsContext(bitmapImageRep:r);clear.draw(in:NSRect(x:(Double(w)-e)/2,y:(Double(h)-e)/2,width:e,height:e));NSGraphicsContext.current=nil
  return r.representation(using:.png,properties:[:])!}
 for s in [100,125,150,200,400]{let k={(v:Int) in Int((Double(v*s)/100).rounded())}
  put("Square44x44Logo.scale-\(s)",png(k(44)));put("StoreLogo.scale-\(s)",png(k(50)))
  for (n,w,h) in [("Square71x71Logo",71,71),("Square150x150Logo",150,150),("Square310x310Logo",310,310),("Wide310x150Logo",310,150)]{put("\(n).scale-\(s)",tile(k(w),k(h)))}}
 for p in [16,20,24,30,32,36,40,48,60,64,72,80,96,256]{for f in ["","_altform-unplated","_altform-lightunplated"]{put("Square44x44Logo.targetsize-\(p)\(f)",png(p))}}
}else{
 let all=[16,20,24,32,40,48,64,128,256].map{($0,png($0))};var ico=Data(),at=6+16*all.count
 let le={(v:Int,n:Int) in for i in 0..<n{ico.append(UInt8(v>>(8*i)&255))}}
 le(0,2);le(1,2);le(all.count,2)
 for (p,d) in all{le(p&255,1);le(p&255,1);le(0,2);le(1,2);le(32,2);le(d.count,4);le(at,4);at+=d.count}
 for (_,d) in all{ico.append(d)}
 try! ico.write(to:URL(fileURLWithPath:"app/aphelion.ico"))
 for f in ["app/aphelion.png",".github/media/icon.png"]{try! png(256).write(to:URL(fileURLWithPath:f))}
}
