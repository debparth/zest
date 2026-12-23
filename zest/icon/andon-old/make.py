# Draws the Andon icon candidates and a contact sheet at real sizes.
import subprocess
DEF='''<defs>
<linearGradient id="w" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#33291c"/><stop offset="1" stop-color="#17120c"/></linearGradient>
<radialGradient id="p" gradientUnits="userSpaceOnUse" cx="256" cy="330" r="250"><stop offset="0" stop-color="#fff3c9"/><stop offset=".42" stop-color="#f9d673"/><stop offset="1" stop-color="#e2973a"/></radialGradient>
</defs>'''
T='<rect x="24" y="24" width="464" height="464" rx="108" fill="url(#w)"/><rect x="26" y="26" width="460" height="460" rx="106" fill="none" stroke="#fff" stroke-opacity=".09" stroke-width="4"/>'
def r(x,y,w,h,rx,f='url(#p)'): return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{f}"/>'
G='<radialGradient id="g" gradientUnits="userSpaceOnUse" cx="%d" cy="%d" r="%d"><stop offset="0" stop-color="#ffeeb4"/><stop offset=".22" stop-color="#fbd873"/><stop offset=".6" stop-color="#eda544"/><stop offset="1" stop-color="#a95a22"/></radialGradient>'
def panes(f): return r(72,72,96,368,30,f)+r(192,72,248,236,30,f)+r(192,332,248,108,30,f)
A={
# 1: the editor layout as paper panels; the text cursor is the wick and lights them from inside
'1-wick': G%(316,190,330)+T+panes('url(#g)')+r(300,122,32,136,16,'#1d140b'),
# 2: same lamp, the cursor is the flame itself
'2-flame': G%(316,190,300)+T+panes('url(#g)')+r(299,120,34,140,17,'#fffdf2'),
# 3: standing lamp: two posts, two rails, lit paper, cursor as wick
'3-stand': G%(256,262,230)+T+r(150,140,212,232,14,'url(#g)')+r(122,88,30,336,15,'#8a5a2b')+r(360,88,30,336,15,'#8a5a2b')+r(122,126,268,28,14,'#8a5a2b')+r(122,358,268,28,14,'#8a5a2b')+r(241,196,30,122,15,'#1d140b'),
# 4: braces hold the light
'4-braces': T+'<path d="M196 122c-46 0-56 22-56 58v28c0 30-12 48-40 48 28 0 40 18 40 48v28c0 36 10 58 56 58M316 122c46 0 56 22 56 58v28c0 30 12 48 40 48-28 0-40 18-40 48v28c0 36-10 58-56 58" fill="none" stroke="#f3c766" stroke-width="32" stroke-linecap="round" stroke-linejoin="round"/>'
  +r(238,176,36,160,18),
}
for n,b in A.items():
    open(n+'.svg','w').write(f'<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">{DEF}{b}</svg>')
    for s in (16,24,32,48,128,256): subprocess.run(['rsvg-convert','-w',str(s),'-h',str(s),n+'.svg','-o',f'/tmp/claude-1000/s/761015277083/scratchpad/ic-{n}-{s}.png'],check=True)
S='/tmp/claude-1000/s/761015277083/scratchpad/'
cmd=['magick','-size','1160x1120','xc:#1b1d22','-fill','#e9e9ec','-draw','rectangle 700,0 1160,1120']
for i,n in enumerate(A):
    y=20+i*275
    cmd+=[S+f'ic-{n}-256.png','-geometry',f'+20+{y}','-composite']
    for ox in (300,720):
        x=ox
        for s in (128,48,32,24,16):
            cmd+=[S+f'ic-{n}-{s}.png','-geometry',f'+{x}+{y+60}','-composite']; x+=s+22
subprocess.run(cmd+[S+'sheet.png'],check=True)
