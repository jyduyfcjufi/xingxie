"""Original ink and mineral-pigment textures for the engine's calibration project."""
from pathlib import Path
from PIL import Image,ImageDraw,ImageFont,ImageOps
import random,math,subprocess,io
out=Path(__file__).resolve().parents[1]/'project'/'art'
r=random.Random(1837)
S=4
paper='#f4eddd'
ink='#282d29'
def canvas(w,h,base):
    global pic,d
    pic=Image.new('RGB',(w*S,h*S),base);d=ImageDraw.Draw(pic,'RGBA')
def xy(seq):return [(round(x*S),round(y*S)) for x,y in seq]
def path(seq,c):d.polygon(xy(seq),c)
def line(seq,c,w=.7):d.line(xy(seq),c,max(1,round(S*w)),joint='curve')
def dot(x,y,rad,c):d.ellipse((round((x-rad)*S),round((y-rad)*S),round((x+rad)*S),round((y+rad)*S)),c)
def hill(w,h,y,a,color,seed):
    points=[]
    for x in range(-1,w+2):
        q=x*5/w+seed;v=math.sin(2*q)*.56+math.cos(q*4)*.24+math.sin(q*9)*.08+math.cos(q*22)*.04
        points.append((x,y+a*v+r.uniform(-1,1)))
    path([(0,h),*points,(w,h)],color)
def soften(w,top,end,c):
    import PIL.ImageColor
    rgb=PIL.ImageColor.getrgb(c)
    for y in range(top*S,end*S):
        t=(y-top*S)/((end-top)*S-1);d.line((0,y,w*S,y),(*rgb,round(255*t*t*(3-2*t))))
def bird(x,y,k):
    def local(seq):return [(x+a*k,y+b*k) for a,b in seq]
    path(local([(-33,-2),(-15,2),(0,-2),(11,0),(-6,6),(-24,5)]),'#f9f1da')
    line(local([(-24,4),(-49,9),(-56,9)]),ink,1.1*k);line(local([(-23,4),(-46,12)]),ink,.9*k)
    line(local([(3,0),(14,-2),(25,-9),(33,-10)]),ink,4*k)
    line(local([(2,-1),(14,-3),(25,-10),(33,-11)]),'#fff6df',2.8*k)
    dot(x+34*k,y-10*k,3*k,ink);dot(x+34*k,y-12*k,2.1*k,'#ba3823')
    path(local([(36,-11),(56,-10),(36,-9)]),ink)
    for sign in [-1,1]:
        for i in range(9):
            a=-15+2.3*i;b=-51+i*3.1
            path(local([(a,0),(b,sign*(25+2*i)),(b-3,sign*(32+2*i)),(b+5,sign*(28+2*i)),(a+6,0)]),ink)
        path(local([(-18,0),(-35,sign*14),(-30,sign*14),(-32,sign*17),(-22,sign*15),(-25,sign*20),(-16,sign*18),(-18,sign*23),(-5,sign*25),(3,sign*27),(7,sign*17),(10,sign*5),(8,0)]),'#fff9e9')
        for i in range(4):line(local([(2,sign*3),(-8-i*4,sign*(18-i))]),(161,135,92,90),.6*k)
    path(local([(-25,1),(-11,5),(-23,7),(-20,5),(-37,5)]),ink)
def print_out(name,w,h):
    im=pic.resize((w,h),Image.Resampling.LANCZOS)
    for y in range(h):
        for x in range(w):
            a=int(r.gauss(0,2.0));im.putpixel((x,y),tuple(max(0,min(255,c+a)) for c in im.getpixel((x,y))))
    im.save(out/name)
canvas(212,204,paper)
dot(105,81,60,'#c5432c');dot(103,79,58,(249,113,66,40))
for _ in range(90):
    x=r.randrange(20,175);y=r.randrange(36,148);line([(x,y),(x+r.randrange(8,65),y)],(255,234,198,r.randrange(12,88)),.45)
for j,c in enumerate(['#d3c4a7','#a69c81','#69756b','#343f3b']):
    hill(212,204,114+13*j,21+5*j,c,3.1*j+.25);soften(212,124+j*12,165+j*11,paper)
bird(120,78,.90);bird(59,109,.27)
for x,y in [(152,34),(164,39),(159,44),(176,55)]:line([(x-5,y-2),(x-1,y-.8),(x,y+.6),(x+2,y-1),(x+4,y-1.3)],ink,.8)
soften(212,130,204,paper);print_out('plate.png',202,194)
icon=pic.crop((19*S,0,193*S,174*S)).resize((120,120),Image.Resampling.LANCZOS).convert('RGBA');mask=Image.new('L',(120,120),0);ImageDraw.Draw(mask).ellipse((0,0,119,119),255);icon.putalpha(mask);icon.save(out/'icon.png')
for j in range(3):
    w=424 if j==2 else 212
    canvas(w,520,['#c6cdc2','#efceb0','#e9d6b5'][j]);dot(w*.75,144,48 if j!=2 else 58,['#fff1c8','#e6774b','#cc5335'][j]);soften(w,155,315,'#f2e4c8')
    for i,c in enumerate(['#ceae8a','#a5a28b','#62807d','#414e4b']):
        hill(w,520,226+22*i,34+i*6,c,.52+i*.78+j*.74);soften(w,240+i*20,316+i*22,'#dfd9bf')
    path([(0,330),(w,330),(w,520),(0,520)],'#82918a');soften(w,336,520,'#2c4844')
    for _ in range(610):
        x=r.randrange(w);y=r.randrange(331,514);line([(x,y),(x+r.randrange(2,24),y)],(239,211,156,r.randrange(15,95)),r.uniform(.2,1.0))
    for x in range(0,w,22):line([(x,438),(x,520)],ink,2)
    line([(0,437),(w,437)],ink,5);line([(0,434),(w,434)],'#c1a376',1)
    if j==2:
        bird(76,139,.74);bird(362,91,.40);bird(329,115,.25)
        for x,y in [(53,323),(371,348)]:
            for v in [-27,27]:
                line([(x+v,y),(x+v,y-106)],'#9d3b25',6);line([(x+v,y-6),(x+v,y-15)],ink,7)
            path([(x-49,y-108),(x,y-105),(x+49,y-108),(x+45,y-100),(x-45,y-100)],ink);line([(x-41,y-87),(x+41,y-87)],'#a74828',6);line([(x,y-105),(x,y-88)],'#8c391f',10)
    for _ in range(9):
        a=r.uniform(0,2.7);x=r.choice([0,w]);k=1 if x==0 else -1;y=r.uniform(40,212)
        end=(x+k*r.uniform(18,69),y+r.uniform(-43,18));line([(x,y),end],'#413a30',1.5)
        for i in range(56):
            t=r.random();xx=x+(end[0]-x)*t+r.gauss(0,6);yy=y+(end[1]-y)*t+r.gauss(0,5)
            dot(xx,yy,r.uniform(.55,2.7),r.choice(['#7d3024','#b45132','#ad6b3c','#db9a5d','#653624'] if j!=0 else ['#f9ede0','#dca69b','#e8c7b1','#b78a79']))
    print_out(['coast.png','dawn.png','panorama.png'][j],*[ (108,256),(108,256),(192,236)][j])
# Rasterize the portrait and its registered eye patch.
for name in ('lucent','blink'):
    svg=(out/'actor.svg').read_text()
    if name=='blink':svg=svg.replace('id="eyes"','id="eyes" display="none"').replace('id="shut" display="none"','id="shut"')
    im=Image.open(io.BytesIO(subprocess.check_output(['rsvg-convert'],input=svg.encode()))).convert('RGBA').resize((156,234),Image.Resampling.LANCZOS)
    if name=='blink':im=im.crop((40,63,116,89))
    else:
        for y in range(183,234):
            for x in range(im.width):
                rr,g,b,a=im.getpixel((x,y));im.putpixel((x,y),(rr,g,b,int(a*(233-y)/50)))
    im.save(out/(name+'.png'))
