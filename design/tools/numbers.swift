// swift design/tools/numbers.swift   The numbers of the clock (src/pages/clock.js), as shapes out of Aphelion's own font:
// how wide each is and its outline, in thousandths of the size, up from the line they stand on. The last one is the colon, in the middle of their height.
import CoreText
import Foundation
let d=CTFontManagerCreateFontDescriptorsFromURL(URL(fileURLWithPath:"fonts/InterVariable.ttf") as CFURL) as! [CTFontDescriptor]
let axes:[Int:Double]=[0x77676874:600,0x6f70737a:32]
let f=CTFontCreateWithFontDescriptor(CTFontDescriptorCreateCopyWithAttributes(d[0],[kCTFontVariationAttribute:axes] as CFDictionary),1000,nil)
func r(_ v:CGFloat)->String{String(Int(v.rounded()))}
var high:CGFloat=0
for c in "0123456789:"{var u=Array(String(c).utf16),g=[CGGlyph](repeating:0,count:1);CTFontGetGlyphsForCharacters(f,&u,&g,1)
var a=CGSize.zero;CTFontGetAdvancesForGlyphs(f,.horizontal,g,&a,1);let p=CTFontCreatePathForGlyph(f,g[0],nil)!,b=p.boundingBoxOfPath;if c=="0"{high=b.midY}
let up=c==":" ? high-b.midY:0;var s=""
p.applyWithBlock{e in let q=e.pointee.points,P={(i:Int)->String in r(q[i].x)+" "+r(-(q[i].y+up))}
switch e.pointee.type{case .moveToPoint:s+="M"+P(0);case .addLineToPoint:s+="L"+P(0);case .addQuadCurveToPoint:s+="Q"+P(0)+" "+P(1);case .addCurveToPoint:s+="C"+P(0)+" "+P(1)+" "+P(2);case .closeSubpath:s+="Z";@unknown default:break}}
print("[\(r(a.width)),'\(s)'],")}
