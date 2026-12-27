//! Deck's web page (asked for on 2026-12-24): one file holding two linked pages.
//!
//! Opened, it is the Control page for the presenter: the view now and the ones before and after it,
//! its notes, the buttons to go back and on, the clock (how long it has been going and the time of
//! day), and the buttons that open the presentation in a new window of the browser and put it full
//! screen or back. The presentation window (the same file, `#presentacion`) follows what the
//! Control page says, and its own keys, clicks and moving on by itself move the Control page too.
//!
//! The Lienzo is SVG: its paper and each layer once, and each view (in both pages) shows them
//! through its camera, each layer with its own zoom, place and showing. The transitions are the
//! ones of YA! Design: the camera's flights over the Lienzo, and the rest on the two pictures
//! (the one leaving and the one coming) with the browser's own masks and clips.

use crate::app::DocTab;
use crate::deck::Deck;
use serde_json::{json, Value};

/// The page: the Control page and, in the same file, the presentation.
pub fn html(tab: &DocTab, deck: &Deck) -> String {
    // The Lienzo of the first view, and the views on it.
    let page = deck.frames.first().map(|f| f.page).unwrap_or(0).min(tab.doc.pages.len().saturating_sub(1));
    let Some(pg) = tab.doc.pages.get(page) else { return String::new() };
    let (defs, paper, layers) = crate::export::svg_page_layers(tab, page);
    let mut svg_defs = defs;
    svg_defs.push_str(&format!("<g id=\"paper\">{paper}</g>"));
    for (id, body) in &layers {
        svg_defs.push_str(&format!("<g id=\"L{id}\">{body}</g>"));
    }
    // Each layer: its id, where its zoom goes round, whether the Lienzo shows it, and its box.
    let lay: Vec<Value> = pg.layers.iter().map(|l| {
        let a = crate::deckview::anchor(l, pg);
        let b = crate::deckview::layer_box(l, pg);
        json!([l.id.to_string(), a.x, a.y, l.visible, [b.x0, b.y0, b.x1, b.y1]])
    }).collect();
    let views: Vec<Value> = deck
        .frames
        .iter()
        .filter(|f| f.page == page)
        .map(|f| {
            let mut own = serde_json::Map::new();
            for vl in &f.layers {
                own.insert(vl.id.to_string(), json!([if vl.visible { 1 } else { 0 }, vl.zoom, vl.dx, vl.dy]));
            }
            // The layers that come in with an effect: its number, when it starts and how long.
            let mut fx = serde_json::Map::new();
            for (id, e, delay, secs, _) in crate::deckview::layer_effects(f, pg).0 {
                fx.insert(id.to_string(), json!([e.code(), delay, secs]));
            }
            json!({
                "cx": f.cx, "cy": f.cy, "w": f.w.max(1.0), "a": f.angle,
                "d": f.duration.max(0.0), "e": f.ease, "auto": f.auto.max(0.0),
                "n": f.name, "t": f.transition.code(), "z": f.zoom, "l": f.in_list,
                "o": f.notes, "L": own, "F": fx,
            })
        })
        .collect();
    let data = json!({
        "views": views, "layers": lay, "aspect": deck.aspect.max(0.1),
        "loop": deck.loops, "bar": deck.nav_bar, "list": deck.frame_list, "mouse": deck.mouse_nav,
        "auto": deck.auto_default.max(0.0), "progress": deck.progress, "notes": deck.html_notes,
        "plan": deck.plan_minutes.max(0.0), "title": tab.doc.title,
    });
    // (No «</» inside the script.)
    let data = serde_json::to_string(&data).unwrap_or_default().replace("</", "<\\/");
    let bg = format!("#{:02x}{:02x}{:02x}", (deck.background.r * 255.0).round() as u8, (deck.background.g * 255.0).round() as u8, (deck.background.b * 255.0).round() as u8);
    TEMPLATE
        .replace("@@TITLE@@", &tab.doc.title.replace('&', "&amp;").replace('<', "&lt;"))
        .replace("@@BG@@", &bg)
        .replace("@@ASPECT@@", &format!("{:.4}", deck.aspect.max(0.1)))
        .replace("@@DEFS@@", &svg_defs)
        .replace("@@DATA@@", &data)
}

const TEMPLATE: &str = r##"<!doctype html>
<html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>@@TITLE@@</title>
<style>
html,body{margin:0;height:100%;overflow:hidden;font-family:-apple-system,system-ui,sans-serif}
body.pres{background:@@BG@@}
body.ctl{background:#161618;color:#eeeef0}
#stage{position:absolute;inset:0;display:none}
.pane{position:absolute;inset:0;will-change:transform,opacity}
.pane svg{width:100%;height:100%;display:block}
#veil{position:fixed;inset:0;background:#000;opacity:0;pointer-events:none}
#list{position:fixed;left:14px;top:14px;max-height:70%;overflow:auto;padding:6px;border-radius:12px;background:rgba(30,30,32,.82);color:#eee;font-size:13px;display:none}
#list div{padding:4px 10px;border-radius:7px;cursor:pointer}#list div:hover{background:rgba(255,255,255,.14)}
#bar{position:fixed;left:50%;bottom:14px;transform:translateX(-50%);display:none;gap:6px;align-items:center;padding:6px 10px;border-radius:14px;background:rgba(30,30,32,.72);color:#eee;font-size:13px;opacity:0;transition:opacity .3s}
body.pres:hover #bar{opacity:1}
#bar button{background:none;border:0;color:#eee;font-size:16px;cursor:pointer;padding:2px 8px}
#prog{position:fixed;left:0;bottom:0;height:3px;width:0;background:#0a84ff;transition:width .3s;pointer-events:none}
#pnotes{position:fixed;left:50%;bottom:64px;transform:translateX(-50%);max-width:72%;padding:10px 16px;border-radius:12px;background:rgba(30,30,32,.9);color:#eee;font-size:15px;line-height:1.4;white-space:pre-wrap;display:none}
#tap{position:fixed;inset:0;display:none;align-items:center;justify-content:center;background:rgba(0,0,0,.55);color:#fff;font-size:22px;cursor:pointer}
#ctl{display:none;position:absolute;inset:0;padding:14px 18px;box-sizing:border-box;flex-direction:column;gap:14px}
#ctl .row{display:flex;align-items:center;justify-content:center;gap:10px;flex-wrap:wrap;flex:none;min-width:0}
#vname{font-size:20px;font-weight:700;max-width:46%;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
#where{color:#9a9aa2;font-size:13px;margin-right:8px;white-space:nowrap}
#clock{font:600 24px ui-monospace,Menlo,monospace;white-space:nowrap}
#hour{color:#9a9aa2;font-size:14px;margin-right:4px;white-space:nowrap}
#ctl button{background:#2c2c30;color:#eeeef0;border:1px solid #3a3a40;border-radius:8px;padding:6px 12px;font-size:13px;cursor:pointer;white-space:nowrap;flex:none}
#ctl .row button{padding:7px 16px;font-size:14px}
#ctl button:hover{background:#38383d}
#ctl button.main{background:#0a84ff;border-color:#0a84ff}
#ctl button.on{background:#ff9f0a;border-color:#ff9f0a;color:#1c1c1e}
#ctl button#cend{border-color:#ff453a;color:#ff6b5b}
#views{flex:1;min-height:0;display:grid;grid-template-columns:3fr 1fr;gap:18px}
#vnow{min-height:0}
#vnow .box,#side .box{flex:none;align-self:center}
#side{display:flex;flex-direction:column;gap:12px;min-height:0;min-width:0}
.view{display:flex;flex-direction:column;gap:6px;min-width:0}
.box{position:relative;width:100%;aspect-ratio:@@ASPECT@@;background:@@BG@@;border-radius:6px;overflow:hidden;outline:1px solid rgba(255,255,255,.14)}
.box svg{position:absolute;inset:0;width:100%;height:100%}
.box.none::after{content:attr(data-none);position:absolute;inset:0;display:flex;align-items:center;justify-content:center;color:#9a9aa2;font-size:13px;background:#202024}
.view .lab{font-size:12px;color:#9a9aa2;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.view.now .box{outline:2px solid #0a84ff}
.view.side .box{cursor:pointer}
#notesbar{display:flex;align-items:center;gap:8px;color:#9a9aa2;font-size:12px}
#notesbar span{margin-right:auto;font-weight:600}
#notes{flex:1;min-height:60px;background:rgba(255,255,255,.05);border-radius:10px;padding:12px 16px;overflow-y:auto;white-space:pre-wrap;line-height:1.45;font-size:20px}
#gofull{position:fixed;left:50%;bottom:18px;transform:translateX(-50%);display:none;padding:8px 14px;border-radius:10px;background:rgba(10,132,255,.92);color:#fff;font-size:13px;cursor:pointer}
</style></head>
<body>
<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>@@DEFS@@</defs></svg>
<div id="stage"><div class="pane" id="pa"></div><div class="pane" id="pb"></div></div>
<div id="veil"></div><div id="list"></div><div id="prog"></div><div id="pnotes"></div>
<div id="bar"><button id="bm" title="Vistas">☰</button><button id="bp" title="Anterior">‹</button><span id="bn"></span><button id="bx" title="Siguiente">›</button><button id="bo" title="Notas (N)">✎</button><button id="bf" title="Pantalla completa">⤢</button></div>
<div id="tap">Pantalla completa: haz clic aquí</div>
<div id="ctl">
<div id="views">
<div class="view now" id="vnow"><div class="lab">Vista activa</div><div class="box"></div>
<div class="row" id="r1"><span id="vname"></span><span id="where"></span><span id="clock">0:00</span><span id="hour"></span><button id="cpause" title="Detiene el reloj y el avance automático, o los sigue">Pausar</button><button id="creset" title="El reloj a cero">Reiniciar reloj</button></div>
<div class="row" id="r2"><button id="cprev" title="Vista anterior (←)">‹ Anterior</button><button id="cnext" class="main" title="Vista siguiente (→)">Siguiente ›</button><button id="copen" title="Abre la presentación en una ventana nueva">Abrir presentación</button><button id="cfull" title="La ventana de la presentación a pantalla completa, o como estaba">Pantalla completa</button><button id="cend" title="Cierra la ventana de la presentación y detiene el reloj">Terminar</button></div>
</div>
<div id="side">
<div class="view side" id="vprev"><div class="lab">Vista anterior</div><div class="box" data-none="Es la primera"></div><div class="lab name"></div></div>
<div class="view side" id="vnext"><div class="lab">Vista siguiente</div><div class="box" data-none="Fin de la presentación"></div><div class="lab name"></div></div>
<div id="notesbar"><span>Notas</span><button id="nsm" title="Letra más pequeña">A−</button><button id="nbg" title="Letra más grande">A+</button></div>
<div id="notes"></div>
</div>
</div>
<div id="gofull">Pantalla completa: haz clic en cualquier sitio</div>
</div>
<script>
const D=@@DATA@@;
const V=D.views,A=D.aspect,LAY=D.layers,NS='http://www.w3.org/2000/svg';
const $=id=>document.getElementById(id);
function mk(t,a){const e=document.createElementNS(NS,t);for(const k in a)e.setAttribute(k,a[k]);return e;}
// A viewport: its own SVG with the camera holding the paper and every layer (each in a group of
// its own for its effect, `f`, with the rectangle that uncovers it, `r`).
let CPN=0;
function viewport(parent){const vw=1600,vh=1600/A,s=mk('svg',{viewBox:'0 0 '+vw+' '+vh,preserveAspectRatio:'xMidYMid meet'}),defs=mk('defs'),cam=mk('g');s.appendChild(defs);s.appendChild(cam);cam.appendChild(mk('use',{href:'#paper'}));const g={};for(const l of LAY){const e=mk('g'),f=mk('g'),cid='cp'+(++CPN),cp=mk('clipPath',{id:cid,clipPathUnits:'userSpaceOnUse'}),r=mk('rect');cp.appendChild(r);defs.appendChild(cp);
// Its brightness (the fade to black): its colours scaled toward black, its shape kept.
const fid='fb'+CPN,flt=mk('filter',{id:fid,'color-interpolation-filters':'sRGB'}),ct=mk('feComponentTransfer'),fn=['feFuncR','feFuncG','feFuncB'].map(t=>mk(t,{type:'linear',slope:1}));for(const q of fn)ct.appendChild(q);flt.appendChild(ct);defs.appendChild(flt);
f.appendChild(mk('use',{href:'#L'+l[0]}));e.appendChild(f);cam.appendChild(e);g[l[0]]={e,f,r,cid,fid,fn};}parent.appendChild(s);return {svg:s,cam,g,vw,vh};}
// A view's look: its camera and each layer's showing, zoom and place.
function lookOf(i){const v=V[i],L={};for(const l of LAY){const o=v.L[l[0]]||[l[3]?1:0,100,0,0];L[l[0]]={o:o[0],k:o[1]/100,dx:o[2],dy:o[3],ax:l[1],ay:l[2]};}return {cx:v.cx,cy:v.cy,w:v.w,a:v.a,L};}
function put(vp,c){const s=Math.min(vp.vw/c.w,vp.vh/(c.w/A));vp.cam.setAttribute('transform','translate('+vp.vw/2+' '+vp.vh/2+') scale('+s+') rotate('+(-c.a)+') translate('+(-c.cx)+' '+(-c.cy)+')');for(const id in c.L){const l=c.L[id],x=vp.g[id];if(!x)continue;const e=x.e;e.setAttribute('transform','translate('+(l.ax+l.dx)+' '+(l.ay+l.dy)+') scale('+l.k+') translate('+(-l.ax)+' '+(-l.ay)+')');e.setAttribute('opacity',l.o);e.style.display=l.o>0.003?'':'none';}}
// The layers' own display effects (as YA! Design shows them): a change of place round the layer's
// middle, how much of it shows and the part of its box uncovered, at `t` (0..1).
function mul(p,q){return [p[0]*q[0]+p[2]*q[1],p[1]*q[0]+p[3]*q[1],p[0]*q[2]+p[2]*q[3],p[1]*q[2]+p[3]*q[3],p[0]*q[4]+p[2]*q[5]+p[4],p[1]*q[4]+p[3]*q[5]+p[5]];}
function T(x,y){return [1,0,0,1,x,y];}function S(x,y){return [x,0,0,y===undefined?x:y,0,0];}function R(a){const c=Math.cos(a),s=Math.sin(a);return [c,s,-s,c,0,0];}
function about(cx,cy,m){return mul(mul(T(cx,cy),m),T(-cx,-cy));}
function fxAt(k,t,cx,cy,w,h){t=Math.max(0,Math.min(1,t));const out=1-Math.pow(1-t,3),span=Math.max(w,h,1),fade=Math.min(1,t/.35),all=[0,0,1,1],I=[1,0,0,1,0,0],P=Math.PI;
switch(k){
case 1:return {m:I,o:out,p:all};
case 2:return {m:T(-(1-out)*span*1.6,0),o:fade,p:all};
case 3:return {m:T((1-out)*span*1.6,0),o:fade,p:all};
case 4:return {m:T(0,-(1-out)*span*1.6),o:fade,p:all};
case 5:return {m:T(0,(1-out)*span*1.6),o:fade,p:all};
case 6:return {m:about(cx,cy,S(.25+.75*out)),o:out,p:all};
case 7:return {m:about(cx,cy,S(1+1.2*(1-out))),o:out,p:all};
case 8:return {m:about(cx,cy,mul(R((1-out)*2*P),S(.3+.7*out))),o:fade,p:all};
case 9:return {m:about(cx,cy,mul(R((1-out)*4*P),S(Math.max(.001,out)))),o:out,p:all};
case 10:return {m:T(0,-(1-bounce(t))*span*1.2),o:fade,p:all};
case 11:{const s=t>=1?1:1-Math.exp(-7*t)*Math.cos(t*18);return {m:about(cx,cy,S(Math.max(.001,s))),o:fade,p:all};}
case 12:return {m:about(cx,cy,S(1+.18*Math.sin(t*P))),o:out,p:all};
case 13:{const amp=span*.06*(1-t);return {m:T(Math.sin(t*55)*amp,Math.cos(t*41)*amp*.5),o:fade,p:all};}
case 14:{const a=.45*(1-t)*Math.cos(t*16),py=cy-h/2;return {m:mul(mul(T(cx,py),R(a)),T(-cx,-py)),o:fade,p:all};}
case 15:return {m:about(cx,cy,S(Math.max(.001,out),1)),o:fade,p:all};
case 16:return {m:about(cx,cy,S(1,Math.max(.001,out))),o:fade,p:all};
case 17:return {m:I,o:1,p:[0,0,out,1]};
case 18:return {m:I,o:1,p:[0,0,1,out]};
case 19:return {m:I,o:1,p:[.5-out/2,0,.5+out/2,1]};
case 20:return {m:mul(T(0,-(1-out)*span*1.4),about(cx,cy,R(-(1-out)*.5))),o:fade,p:all};
case 21:return {m:T(0,(1-out)*span*.35),o:out,p:all};
case 22:return {m:I,o:t*t*(3-2*t),p:all};
case 23:{if(t<.5)return {m:I,o:t/.5,p:all,b:0};const u=(t-.5)/.5;return {m:I,o:1,p:all,b:u*u*(3-2*u)};}}
return {m:I,o:1,p:all};}
function fxReset(vp){for(const id in vp.g){const x=vp.g[id];x.f.removeAttribute('transform');x.f.removeAttribute('opacity');x.f.removeAttribute('clip-path');x.f.removeAttribute('filter');}}
// The layers of view `i` that come in with an effect, hidden until it starts.
function fxHide(vp,i){fxReset(vp);const F=V[i].F||{};for(const id in F){const x=vp.g[id];if(x)x.f.setAttribute('opacity',0);}}
let fxRun=0;
function fxStart(vp,i){const run=++fxRun,F=V[i].F||{},ids=Object.keys(F);if(!ids.length){fxReset(vp);return;}const t0=performance.now(),box={};for(const l of LAY)box[l[0]]=l[4];
function frame(now){if(run!=fxRun)return;const s=(now-t0)/1000;let busy=false;for(const id of ids){const x=vp.g[id];if(!x)continue;const q=F[id],b=box[id]||[0,0,1,1],w=b[2]-b[0],h=b[3]-b[1];if(s<q[1]){x.f.setAttribute('opacity',0);busy=true;continue;}const tt=Math.min(1,(s-q[1])/Math.max(.01,q[2]));if(tt<1)busy=true;const r=fxAt(q[0],tt,(b[0]+b[2])/2,(b[1]+b[3])/2,w,h);x.f.setAttribute('transform','matrix('+r.m.join(' ')+')');x.f.setAttribute('opacity',r.o);if(r.b!==undefined&&r.b<1){for(const fq of x.fn)fq.setAttribute('slope',r.b);x.f.setAttribute('filter','url(#'+x.fid+')');}else x.f.removeAttribute('filter');if(r.p[0]>0||r.p[1]>0||r.p[2]<1||r.p[3]<1){x.r.setAttribute('x',b[0]+w*r.p[0]);x.r.setAttribute('y',b[1]+h*r.p[1]);x.r.setAttribute('width',Math.max(0,w*(r.p[2]-r.p[0])));x.r.setAttribute('height',Math.max(0,h*(r.p[3]-r.p[1])));x.f.setAttribute('clip-path','url(#'+x.cid+')');}else x.f.removeAttribute('clip-path');}
if(busy)requestAnimationFrame(frame);else fxReset(vp);}
requestAnimationFrame(frame);}
function ease(k,t){t=Math.max(0,Math.min(1,t));if(k==0)return t;if(k==2){const c=1.6;return 1+(c+1)*Math.pow(t-1,3)+c*Math.pow(t-1,2);}if(k==3)return t*t*t;if(k==4)return 1-Math.pow(1-t,3);if(k==5)return t<.5?4*t*t*t:1-Math.pow(-2*t+2,3)/2;return t*t*(3-2*t);}
function bounce(t){const n=7.5625,d=2.75;t=Math.max(0,Math.min(1,t));if(t<1/d)return n*t*t;if(t<2/d){t-=1.5/d;return n*t*t+.75;}if(t<2.5/d){t-=2.25/d;return n*t*t+.9375;}t-=2.625/d;return n*t*t+.984375;}
function h01(n){const x=Math.sin(n*12.9898+78.233)*43758.5453;return x-Math.floor(x);}
// Between two looks: the camera flies (going out by `z` percent halfway), each layer goes.
function between(a,b,t,z){const dist=Math.hypot(b.cx-a.cx,b.cy-a.cy),far=Math.min(dist/Math.max(a.w,b.w),2)*Math.max(-.9,Math.min(2,z/100)),lift=Math.max(.1,1+far*Math.sin(Math.PI*t));let da=b.a-a.a;while(da>180)da-=360;while(da<-180)da+=360;const L={};for(const id in b.L){const p=a.L[id]||b.L[id],q=b.L[id];L[id]={o:p.o+(q.o-p.o)*t,k:p.k+(q.k-p.k)*t,dx:p.dx+(q.dx-p.dx)*t,dy:p.dy+(q.dy-p.dy)*t,ax:q.ax,ay:q.ay};}return {cx:a.cx+(b.cx-a.cx)*t,cy:a.cy+(b.cy-a.cy)*t,w:Math.exp(Math.log(a.w)+(Math.log(b.w)-Math.log(a.w))*t)*lift,a:a.a+da*t,L};}
function clock(s){s=Math.max(0,Math.floor(s));const h=Math.floor(s/3600),m=Math.floor(s/60)%60,x=s%60;return (h?h+':'+String(m).padStart(2,'0'):m)+':'+String(x).padStart(2,'0');}

// ---- The presentation window
function presentation(){
document.body.className='pres';$('stage').style.display='block';
const pa=$('pa'),pb=$('pb'),veil=$('veil'),stage=$('stage'),PA=viewport(pa),PB=viewport(pb),prog=$('prog'),pn=$('pnotes');
pa.style.visibility='hidden';
let at=0,cur=V.length?lookOf(0):null,anim=0,timer=null,wantNotes=false,swiped=false,drag=null;
if(D.bar)$('bar').style.display='flex';if(!D.list)$('bm').style.display='none';if(!D.notes)$('bo').style.display='none';
const dc=document.createElement('canvas');dc.width=40;dc.height=24;
function clip(c){pb.style.clipPath=c;pb.style.webkitClipPath=c;}
function mask(m,size){const s=pb.style;s.maskImage=m;s.webkitMaskImage=m;s.maskSize=s.webkitMaskSize=size||'100% 100%';s.maskRepeat=s.webkitMaskRepeat=size?'repeat':'no-repeat';s.maskPosition=s.webkitMaskPosition='0 0';}
function plain(){for(const p of [pa,pb]){p.style.transform='';p.style.opacity='';p.style.visibility='';p.style.clipPath='';p.style.webkitClipPath='';p.style.maskImage='';p.style.webkitMaskImage='';}stage.style.transform='';veil.style.opacity=0;pa.style.visibility='hidden';}
function effect(t,k,e){const B=pb.style,P=pa.style;switch(t){
case 2:B.opacity=e;break;
case 3:if(k<.5){B.visibility='hidden';veil.style.opacity=2*k;}else{B.visibility='visible';P.visibility='hidden';veil.style.opacity=2-2*k;}break;
case 5:B.transform='rotate('+((1-e)*360)+'deg) scale('+Math.max(.001,e)+')';B.opacity=Math.min(1,e*2);break;
case 6:B.transform='translateY('+(-(1-bounce(k))*100)+'%)';break;
case 7:{const amp=Math.min(innerWidth,innerHeight)*.025*(1-k);stage.style.transform='translate('+(Math.sin(k*70)*amp)+'px,'+(Math.cos(k*53)*amp*.7)+'px)';B.opacity=Math.min(1,k/.25);}break;
case 8:{const reach=Math.hypot(innerWidth,innerHeight),g=[];for(let b=0;b<7;b++){const x=12+76*h01(b*7+11),y=12+76*h01(b*7+13),late=h01(b*7+17)*.3,u=Math.max(0,Math.min(1,(e-late)/(1-late))),r=reach*.72*u*Math.sqrt(u);g.push('radial-gradient(circle at '+x+'% '+y+'%, #000 '+r+'px, transparent '+(r+Math.max(2,r*.06))+'px)');}mask(e>=.995?'none':g.join(','));}break;
case 9:{const cell=Math.max(14,Math.min(40,Math.min(innerWidth,innerHeight)/24)),r=cell*.75*e;mask(e>=.995?'none':'radial-gradient(circle, #000 '+r+'px, transparent '+(r+1)+'px)',cell+'px '+cell+'px');}break;
case 10:clip('inset(0 '+((1-e)*100)+'% 0 0)');break;
case 11:clip('circle('+(e*75)+'% at 50% 50%)');break;
case 12:{const n=9,p=[];for(let i=0;i<n;i++){const y0=i*100/n,y1=y0+100/n*e;p.push('0% '+y0+'%','100% '+y0+'%','100% '+y1+'%','0% '+y1+'%');}clip('polygon('+p.join(',')+')');}break;
case 13:P.transform='translateX('+(-e*100)+'%)';B.transform='translateX('+((1-e)*100)+'%)';break;
case 14:B.transform='translateX('+((1-e)*100)+'%)';break;
case 15:B.transform='scale('+(.35+.65*e)+')';B.opacity=e;break;
case 16:{if(e>=.995){mask('none');break;}const c=dc.getContext('2d'),im=c.createImageData(40,24);for(let i=0;i<960;i++)im.data[i*4+3]=h01(i+101)<e?255:0;c.putImageData(im,0,0);mask('url('+dc.toDataURL()+')');}break;}}
function show(i){$('bn').textContent=(i+1)+' / '+V.length+(V[i].n?' · '+V[i].n:'');if(D.progress)prog.style.width=((i+1)/V.length*100)+'%';pn.textContent=V[i].o||'';pn.style.display=(wantNotes&&V[i].o)?'block':'none';}
let stopped=false;
function later(b){if(stopped)return;const a=b.auto>0?b.auto:D.auto;if(a>0&&(at+1<V.length||D.loop))timer=setTimeout(()=>go(at+1),a*1000);}
function tell(i){try{if(window.opener)window.opener.postMessage({k:'at',i},'*');}catch(e){}}
function go(i,quiet,now){if(!V.length)return;if(i<0)i=0;if(i>=V.length)i=D.loop?0:V.length-1;const b=V[i],to=lookOf(i),a=cur,run=++anim,d=Math.max(.01,b.d)*1000,t0=performance.now();
at=i;show(i);clearTimeout(timer);plain();if(!quiet)tell(i);
// Its layers with an effect of their own come in once it's there (hidden on the way).
fxHide(PB,i);
if(now||b.t==4||b.d<=0||!a){cur=to;put(PB,cur);fxStart(PB,i);later(b);return;}
const cam=b.t==0||b.t==1;if(!cam){put(PA,a);pa.style.visibility='visible';put(PB,to);}
function done(){plain();cur=to;put(PB,cur);fxStart(PB,i);later(b);}
function step(t){if(run!=anim)return;const k=Math.min(1,(t-t0)/d),e=ease(b.t==6?0:b.e,k);if(cam){cur=between(a,to,e,b.t==0?b.z:0);put(PB,cur);}else effect(b.t,k,e);if(k<1)requestAnimationFrame(step);else done();}
requestAnimationFrame(step);}
function toggleNotes(){if(!D.notes)return;wantNotes=!wantNotes;pn.style.display=(wantNotes&&V[at]&&V[at].o)?'block':'none';}
function full(){const el=document.documentElement;if(document.fullscreenElement){document.exitFullscreen();return;}let p=null;try{p=el.requestFullscreen();}catch(e){}if(p&&p.catch)p.catch(()=>{$('tap').style.display='flex';});else if(!p)$('tap').style.display='flex';}
$('tap').onclick=()=>{$('tap').style.display='none';try{document.documentElement.requestFullscreen();}catch(e){}};
const list=$('list');V.forEach((f,i)=>{if(!f.l)return;const d=document.createElement('div');d.textContent=(i+1)+'. '+(f.n||'Vista '+(i+1));d.onclick=e=>{e.stopPropagation();list.style.display='none';go(i);};list.appendChild(d);});
$('bm').onclick=e=>{e.stopPropagation();list.style.display=list.style.display=='block'?'none':'block';};
$('bp').onclick=e=>{e.stopPropagation();go(at-1);};$('bx').onclick=e=>{e.stopPropagation();go(at+1);};
$('bo').onclick=e=>{e.stopPropagation();toggleNotes();};$('bf').onclick=e=>{e.stopPropagation();full();};
if(D.mouse){stage.addEventListener('wheel',e=>{if(!cur)return;e.preventDefault();anim++;cur.w*=Math.exp(e.deltaY*.0015);put(PB,cur);},{passive:false});
stage.addEventListener('mousedown',e=>{if(cur)drag={x:e.clientX,y:e.clientY,c:Object.assign({},cur),moved:false};});
window.addEventListener('mousemove',e=>{if(!drag)return;const dx=e.clientX-drag.x,dy=e.clientY-drag.y;if(Math.hypot(dx,dy)>4)drag.moved=true;if(!drag.moved)return;anim++;const r=pb.getBoundingClientRect(),s=Math.min(r.width/drag.c.w,r.height/(drag.c.w/A)),ang=drag.c.a*Math.PI/180;cur.cx=drag.c.cx-(dx*Math.cos(ang)-dy*Math.sin(ang))/s;cur.cy=drag.c.cy-(dx*Math.sin(ang)+dy*Math.cos(ang))/s;put(PB,cur);});
window.addEventListener('mouseup',()=>{setTimeout(()=>{drag=null;},0);});}
document.addEventListener('keydown',e=>{if(['ArrowRight','ArrowDown','PageDown',' ','Enter'].includes(e.key)){go(at+1);e.preventDefault();}else if(['ArrowLeft','ArrowUp','PageUp','Backspace'].includes(e.key)){go(at-1);e.preventDefault();}else if(e.key=='Home')go(0);else if(e.key=='End')go(V.length-1);else if(e.key=='f')full();else if(e.key=='n'||e.key=='N')toggleNotes();});
stage.addEventListener('click',e=>{if(swiped||(drag&&drag.moved))return;go(e.shiftKey?at-1:at+1);});
// A swipe moves on (to the left) or back (to the right), on a touch screen.
let tx=null,ty=null;
stage.addEventListener('touchstart',e=>{if(e.touches.length!=1){tx=null;return;}tx=e.touches[0].clientX;ty=e.touches[0].clientY;},{passive:true});
stage.addEventListener('touchend',e=>{if(tx===null)return;const t=e.changedTouches[0],dx=t.clientX-tx,dy=t.clientY-ty;tx=null;if(Math.abs(dx)>50&&Math.abs(dx)>Math.abs(dy)*1.4){swiped=true;setTimeout(()=>{swiped=false;},400);go(dx<0?at+1:at-1);}},{passive:true});
// What the Control page says.
window.addEventListener('message',e=>{const m=e.data||{};if(m.k=='go')go(m.i,true,m.now);else if(m.k=='full')full();else if(m.k=='pause'){stopped=!!m.on;clearTimeout(timer);if(!stopped&&V[at])later(V[at]);}});
if(V.length){put(PB,cur);show(0);fxHide(PB,0);fxStart(PB,0);later(V[0]);}
try{if(window.opener)window.opener.postMessage({k:'ready'},'*');}catch(e){}
}

// ---- The Control page
function control(){
document.body.className='ctl';$('ctl').style.display='flex';
document.title='Control · '+document.title;
// Full screen from the start: asked at once; where the browser wants a click first, at the first
// click or key anywhere (not the ones that open or show the presentation's window).
let wantFull=true;
function enterFull(){if(!wantFull||document.fullscreenElement)return;wantFull=false;$('gofull').style.display='none';try{const p=document.documentElement.requestFullscreen();if(p&&p.catch)p.catch(()=>{wantFull=true;$('gofull').style.display='block';});}catch(e){wantFull=true;$('gofull').style.display='block';}}
enterFull();
document.addEventListener('pointerdown',e=>{if(e.target&&(e.target.id=='copen'||e.target.id=='cfull'||e.target.id=='cend'))return;enterFull();},true);
document.addEventListener('keydown',()=>enterFull(),true);
const box=id=>document.querySelector('#'+id+' .box'),P=viewport(box('vprev')),N=viewport(box('vnow')),X=viewport(box('vnext'));
let at=0,pres=null,t0=null,size=20,paused=false,held=0;
function near(i){if(i<0)return D.loop&&V.length>1?V.length-1:-1;if(i>=V.length)return D.loop&&V.length>1?0:-1;return i;}
function name(i){return (i+1)+(V[i].n?' · '+V[i].n:'');}
function label(id,t){const l=document.querySelector('#'+id+' .name');if(l)l.textContent=t;}
function paint(vp,id,i){const b=box(id);if(i<0){b.classList.add('none');vp.svg.style.display='none';label(id,'');return;}b.classList.remove('none');vp.svg.style.display='';put(vp,lookOf(i));label(id,name(i));}
// Under the active view: its name, where it is, the clock with Pausar and Reiniciar reloj, then
// the buttons (asked for on 2026-12-26).
function show(){if(!V.length){$('vname').textContent='Sin vistas';$('where').textContent='';return;}paint(N,'vnow',at);paint(P,'vprev',near(at-1));paint(X,'vnext',near(at+1));$('vname').textContent=V[at].n||('Vista '+(at+1));$('vname').title=D.title||'';$('where').textContent=(at+1)+' de '+V.length;const o=V[at].o||'';$('notes').textContent=o||'Esta vista no tiene notas.';$('notes').style.color=o?'#eeeef0':'#9a9aa2';}
function send(m){if(pres&&!pres.closed){try{pres.postMessage(m,'*');}catch(e){}}}
function go(i){if(!V.length)return;i=near(i);if(i<0)return;at=i;show();send({k:'go',i});if(t0===null)t0=Date.now();}
function open(){const url=location.href.split('#')[0]+'#presentacion';if(!pres||pres.closed){pres=window.open(url,'yad-presentacion','popup,width='+Math.round(screen.availWidth*.8)+',height='+Math.round(screen.availHeight*.8));}else pres.focus();if(t0===null)t0=Date.now();}
$('cprev').onclick=()=>go(at-1);$('cnext').onclick=()=>go(at+1);$('copen').onclick=open;
$('cfull').onclick=()=>{if(!pres||pres.closed)open();try{pres.moveTo(0,0);pres.resizeTo(screen.availWidth,screen.availHeight);}catch(e){}send({k:'full'});};
// Pausar stops the clock and the views moving on by themselves (Continuar goes on); Reiniciar
// reloj sets it to zero; Terminar closes the presentation's window and stops the clock.
function elapsed(){return t0===null?0:(paused?held:(Date.now()-t0)/1000);}
function pause(on){if(on==paused)return;if(on){held=elapsed();paused=true;}else{paused=false;if(t0!==null)t0=Date.now()-held*1000;}$('cpause').textContent=paused?'Continuar':'Pausar';$('cpause').classList.toggle('on',paused);send({k:'pause',on:paused});tick();}
$('cpause').onclick=()=>pause(!paused);
$('creset').onclick=()=>{t0=Date.now();held=0;tick();};
$('cend').onclick=()=>{pause(true);if(pres&&!pres.closed){try{pres.close();}catch(e){}}pres=null;wantFull=false;if(document.fullscreenElement){try{document.exitFullscreen();}catch(e){}}};
$('vprev').onclick=()=>go(at-1);$('vnext').onclick=()=>go(at+1);
$('nsm').onclick=()=>{size=Math.max(10,size-2);$('notes').style.fontSize=size+'px';};$('nbg').onclick=()=>{size=Math.min(48,size+2);$('notes').style.fontSize=size+'px';};
window.addEventListener('message',e=>{const m=e.data||{};if(m.k=='ready'){send({k:'go',i:at,now:1});send({k:'pause',on:paused});}else if(m.k=='at'&&typeof m.i=='number'){at=m.i;show();}});
document.addEventListener('keydown',e=>{if(['ArrowRight','ArrowDown','PageDown',' ','Enter'].includes(e.key)){go(at+1);e.preventDefault();}else if(['ArrowLeft','ArrowUp','PageUp','Backspace'].includes(e.key)){go(at-1);e.preventDefault();}else if(e.key=='Home')go(0);else if(e.key=='End')go(V.length-1);else if(e.key=='f')$('cfull').onclick();});
function tick(){const s=elapsed(),plan=D.plan*60;$('clock').textContent=clock(s)+(plan>0?' / '+clock(plan):'');$('clock').style.color=plan>0&&s>plan?'#ff6b5b':(plan>0&&s>plan*.85?'#ffb84d':'#eeeef0');$('hour').textContent=new Date().toLocaleTimeString('es',{hour:'2-digit',minute:'2-digit'});}
setInterval(tick,500);tick();show();
// The active, previous and next views each as large as they fit with the presentation's own
// proportions (asked for on 2026-12-26): the active one in its three quarters, the other two in
// the side's column, the notes keeping the rest.
function fitBox(id,W,H){const b=box(id);if(!b)return;let w=Math.max(0,W),h=w/A;if(h>H){h=Math.max(0,H);w=h*A;}b.style.width=Math.floor(w)+'px';b.style.height=Math.floor(h)+'px';}
function labs(id){let s=0;document.querySelectorAll('#'+id+' .lab,#'+id+' .row').forEach(l=>{s+=l.offsetHeight+6;});return s;}
function fitAll(){const vn=$('vnow'),sd=$('side');fitBox('vnow',vn.clientWidth,vn.clientHeight-labs('vnow'));const sw=sd.clientWidth,nb=$('notesbar').offsetHeight,room=sd.clientHeight-nb-60-12*3-labs('vprev')-labs('vnext');const each=Math.max(20,Math.min(sw/A,room/2));fitBox('vprev',sw,each);fitBox('vnext',sw,each);}
window.addEventListener('resize',fitAll);if(window.ResizeObserver)new ResizeObserver(fitAll).observe($('views'));fitAll();
}
if(location.hash.indexOf('#presentacion')==0)presentation();else control();
</script></body></html>
"##;

/// Self-check: the page's Control sizes the active, previous and next views to the presentation's
/// proportions (each as large as fits, never stretched), whatever the window.
pub fn control_page_checks(tab: &DocTab) -> bool {
    let deck = Deck { aspect: 16.0 / 9.0, frames: vec![crate::deck::DeckFrame { page: 0, w: 400.0, ..Default::default() }], ..Default::default() };
    let page = html(tab, &deck);
    let sized = ["function fitBox(", "fitBox('vnow'", "fitBox('vprev'", "fitBox('vnext'", "ResizeObserver(fitAll)", "aspect-ratio:1.7778"].iter().all(|s| page.contains(s)) && !page.contains("aspect-ratio:auto");
    // Under the active view, in this order (asked for on 2026-12-26): its name, the clock, Pausar
    // and Reiniciar reloj; then Anterior, Siguiente, Abrir presentación (on one line), Pantalla
    // completa and Terminar. No bar on top.
    let order = ["id=\"vnow\"", "class=\"box\"", "id=\"vname\"", "id=\"clock\"", "id=\"cpause\"", "id=\"creset\"", "id=\"cprev\"", "id=\"cnext\"", "id=\"copen\"", "id=\"cfull\"", "id=\"cend\"", "id=\"side\""];
    let at: Vec<Option<usize>> = order.iter().map(|s| page.find(s)).collect();
    let in_order = at.iter().all(|a| a.is_some()) && at.windows(2).all(|w| w[0] < w[1]);
    sized && in_order && !page.contains("<header>") && page.contains("white-space:nowrap;flex:none") && page.contains("k=='pause'")
}
