# Draws the Zest icon candidates and a contact sheet at real sizes beside real app icons.
import subprocess, math, os, sys
S=sys.argv[1]+'/'
DEF='''<defs>
<linearGradient id="rind" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffc23d"/><stop offset="1" stop-color="#f08a12"/></linearGradient>
<linearGradient id="dark" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#322f2c"/><stop offset="1" stop-color="#1a1816"/></linearGradient>
<radialGradient id="pulp" gradientUnits="userSpaceOnUse" cx="CX" cy="CY" r="RR"><stop offset="0" stop-color="#ffd257"/><stop offset="1" stop-color="#f9981c"/></radialGradient>
</defs>'''
PITH='#fff6dc'
def pt(cx,cy,r,a): return cx+r*math.cos(math.radians(a)), cy+r*math.sin(math.radians(a))
def seg(cx,cy,r0,r1,a0,a1,gap,rnd,fill):
    # A wedge with parallel gaps and round corners (the stroke rounds them).
    g=gap/2+rnd; ro=r1-rnd
    d=lambda r: math.degrees(math.asin(min(1,g/r)))
    m=(a0+a1)/2; tip=max(r0, g/math.sin(math.radians((a1-a0)/2)))
    p=pt(cx,cy,tip,m); q=pt(cx,cy,ro,a0+d(ro)); s=pt(cx,cy,ro,a1-d(ro))
    return f'<path d="M{p[0]:.1f} {p[1]:.1f}L{q[0]:.1f} {q[1]:.1f}A{ro} {ro} 0 0 1 {s[0]:.1f} {s[1]:.1f}Z" fill="{fill}" stroke="{fill}" stroke-width="{2*rnd}" stroke-linejoin="round"/>'
def svg(b,cx=256,cy=256,rr=200): return f'<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">{DEF.replace("CX",str(cx)).replace("CY",str(cy)).replace("RR",str(rr))}{b}</svg>'
def circ(x,y,r,f): return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{f}"/>'
def tile(f): return f'<rect x="28" y="28" width="456" height="456" rx="108" fill="{f}"/>'
def ring(cx,cy,r,n,off,gap): return ''.join(seg(cx,cy,0,r,off+i*360/n,off+(i+1)*360/n,gap,12,'url(#pulp)') for i in range(n))
clip='<clipPath id="c"><rect x="28" y="28" width="456" height="456" rx="108"/></clipPath>'
A={
# 1: a round slice, no tile
'1-slice': svg(circ(256,256,232,'url(#rind)')+circ(256,256,196,PITH)+ring(256,256,176,6,-90,22),256,256,180),
# 2: a large slice that rises from the corner of a dark tile
'2-corner': svg(clip+tile('url(#dark)')+'<g clip-path="url(#c)">'+circ(28,484,400,'url(#rind)')+circ(28,484,352,PITH)+''.join(seg(28,484,0,322,-90+i*30,-60+i*30,24,12,'url(#pulp)') for i in range(3))+'</g>',28,484,330),
# 3: the letter Z cut out of the peel
'3-z': svg(tile('url(#rind)')+f'<path d="M150 158H362L150 354H362" fill="none" stroke="{PITH}" stroke-width="62" stroke-linecap="round" stroke-linejoin="round"/>'),
# 4: half a slice, tilted
'4-half': svg('<g transform="translate(18 18) scale(.93) rotate(-24 256 256)"><path d="M12 170A244 244 0 0 0 500 170Z" fill="url(#rind)" stroke="url(#rind)" stroke-width="12" stroke-linejoin="round"/>'+f'<path d="M50 170A206 206 0 0 0 462 170Z" fill="{PITH}"/>'+''.join(seg(256,176,0,184,i*45,(i+1)*45,22,11,'url(#pulp)') for i in range(4))+'</g>',256,176,190),
}
for n,b in A.items():
    open(n+'.svg','w').write(b)
    for s in (16,24,32,48,128,256): subprocess.run(['rsvg-convert','-w',str(s),'-h',str(s),n+'.svg','-o',f'{S}ic-{n}-{s}.png'],check=True)
# The one-colour mark for the welcome page: the same slice, six segments in a ring.
mark=circ(256,256,214,'none').replace('/>',' stroke="black" stroke-width="36"/>')+''.join(seg(256,256,0,172,-90+i*60,-30+i*60,24,12,'black') for i in range(6))
open('zest-mark.svg','w').write(f'<svg width="96" height="96" viewBox="0 0 512 512" fill="none" xmlns="http://www.w3.org/2000/svg">{mark}</svg>')
others=sys.argv[2:]
cmd=['magick','-size','1330x1120','xc:#1b1d22','-fill','#e9e9ec','-draw','rectangle 800,0 1330,1120']
for i,n in enumerate(A):
    y=20+i*275
    cmd+=[S+f'ic-{n}-256.png','-geometry',f'+20+{y}','-composite']
    for ox in (300,815):
        x=ox
        for s in (128,48,32,24,16):
            cmd+=[S+f'ic-{n}-{s}.png','-geometry',f'+{x}+{y+10}','-composite']; x+=s+16
        x=ox
        for o in others[:3]+[S+f'ic-{n}-48.png']+others[3:6]:
            cmd+=['(',o,'-resize','48x48',')','-geometry',f'+{x}+{y+170}','-composite']; x+=62
subprocess.run(cmd+[S+'sheet.png'],check=True)
