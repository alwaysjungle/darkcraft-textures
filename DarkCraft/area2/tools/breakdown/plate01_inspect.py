"""Clickable inspector for Plate 01: the reference with every traced stone, seam, fissure, crack and region.
Self-contained (data inline), opens from the folder: Foundation/Inspect.html."""
import os, json
HERE = os.path.dirname(os.path.abspath(__file__)); F = os.path.join(os.path.dirname(os.path.dirname(HERE)), 'breakdown', 'plate01', 'Foundation')
st = json.load(open(os.path.join(F, 'Stones', 'stones.json')))
rp = os.path.join(F, 'Regions', 'regions.json'); rg = json.load(open(rp)) if os.path.exists(rp) else None
data = {'stones': st['stones'], 'seams': st['seams'], 'fissures': st['fissures'], 'counts': st['counts'],
        'regions': [{k: r[k] for k in ('id', 'class', 'name', 'bbox', 'area_px', 'rgb_mean', 'outline', 'stone', 'plan') if k in r} for r in rg['regions']] if rg else [],
        'rcounts': rg['counts'] if rg else None}
HTML = r'''<!doctype html><html><head><meta charset="utf-8"><title>Plate 01 Inspector</title>
<meta name="viewport" content="width=device-width,initial-scale=1"><style>
:root{--bg:#121110;--panel:#1c1a18;--ink:#ece6dc;--dim:#a59c8f;--line:#38332d;--gold:#e0b24a}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--ink);font:13px/1.45 system-ui,Segoe UI,Roboto,sans-serif;display:flex;height:100vh;overflow:hidden}
#view{flex:1;position:relative;overflow:hidden;cursor:grab}#view.drag{cursor:grabbing}
#stage{position:absolute;left:0;top:0;transform-origin:0 0}#stage img{display:block;width:2752px;height:1536px;image-rendering:auto}
svg{position:absolute;left:0;top:0;width:2752px;height:1536px}
#side{width:380px;background:var(--panel);border-left:1px solid var(--line);display:flex;flex-direction:column}
#side h1{font-size:15px;margin:12px 14px 2px}#side .sub{color:var(--dim);margin:0 14px 10px;font-size:12px}
.row{display:flex;flex-wrap:wrap;gap:6px;padding:0 14px 8px}label{display:flex;align-items:center;gap:4px;color:var(--dim);font-size:12px}
input[type=text]{background:#0e0d0c;color:var(--ink);border:1px solid var(--line);padding:5px 8px;border-radius:4px;width:120px}
button{background:#2a2622;color:var(--ink);border:1px solid var(--line);padding:4px 9px;border-radius:4px;cursor:pointer;font-size:12px}
#info{flex:1;overflow:auto;padding:4px 14px 14px;border-top:1px solid var(--line)}#info table{border-collapse:collapse;width:100%}
#info td{padding:2px 4px;border-bottom:1px solid #2a2622;vertical-align:top}#info td:first-child{color:var(--dim);width:42%}
.sw{display:inline-block;width:14px;height:14px;border-radius:3px;vertical-align:middle;border:1px solid #000;margin-right:4px}
.flag{color:#ff6b5b}.k{font-family:ui-monospace,Consolas,monospace}a{color:var(--gold);cursor:pointer}
#hud{position:absolute;left:10px;bottom:10px;background:#000a;padding:4px 8px;border-radius:4px;font-size:12px;color:var(--dim)}
</style></head><body><div id="view"><div id="stage"><img id="ref" src="Reference/Plate01_Shard_Fall.png" alt="Plate 01 reference">
<svg id="ov" viewBox="0 0 2752 1536"></svg></div><div id="hud">scroll = zoom · drag = pan · click = inspect</div></div>
<div id="side"><h1>Plate 01 · The Shard Fall</h1><p class="sub" id="sum"></p>
<div class="row"><label><input type="checkbox" id="lStones" checked>stones</label><label><input type="checkbox" id="lSeams" checked>seams</label>
<label><input type="checkbox" id="lFiss" checked>fissures</label><label><input type="checkbox" id="lOpen" checked>open paths</label><label><input type="checkbox" id="lCracks">cracks</label>
<label><input type="checkbox" id="lRegions">regions</label><label><input type="checkbox" id="lFlag" checked>flags</label></div>
<div class="row"><input type="text" id="q" placeholder="S0101 / J0042 / R0300"><button id="go">Find</button><button id="fit">Fit</button><button id="nextFlag">Next flag</button></div>
<div id="info"><p class="sub">Click a stone, seam, fissure or region.</p></div></div>
<script>const D=__DATA__;
const NS='http://www.w3.org/2000/svg',ov=document.getElementById('ov'),stage=document.getElementById('stage'),view=document.getElementById('view');
const KC={'floor plate':'#5ae6ff','heap shard':'#ffd25a','loose shard':'#7dffa0','clay':'#ff9f78','pebble':'#d27cff'};
const RC={stone:'#ffffff',prop:'#ffcf4a',terrain:'#9fd47a',effect:'#8fc7ff',background:'#b99cff'};
function el(t,a,p){const e=document.createElementNS(NS,t);for(const k in a)e.setAttribute(k,a[k]);(p||ov).appendChild(e);return e}
const g={regions:el('g',{}),stones:el('g',{}),cracks:el('g',{}),seams:el('g',{}),fiss:el('g',{}),open:el('g',{}),flags:el('g',{}),sel:el('g',{})};
const pts=a=>a.map(p=>p[0]+','+p[1]).join(' ');const byId={};
D.regions.forEach(r=>{(r.outline||[]).forEach(o=>{const e=el('polygon',{points:pts(o),fill:RC[r.class]||'#fff','fill-opacity':.12,stroke:RC[r.class]||'#fff','stroke-width':1.2},g.regions);e.onclick=ev=>{ev.stopPropagation();show(r.id)}});byId[r.id]={t:'region',o:r}});
D.stones.forEach(s=>{const e=el('polygon',{points:pts(s.outline),fill:KC[s.kind],'fill-opacity':.08,stroke:KC[s.kind],'stroke-width':1.6},g.stones);e.onclick=ev=>{ev.stopPropagation();show(s.id)};
 s.cracks.forEach(c=>el('polyline',{points:pts(c),fill:'none',stroke:'#ff5edb','stroke-width':.8},g.cracks));
 (s.open_edges||[]).forEach(e=>el('polyline',{points:pts(e.path),fill:'none',stroke:'#ff3b2f','stroke-width':2.5,'stroke-dasharray':'7 5'},g.open));byId[s.id]={t:'stone',o:s}});
D.seams.forEach(j=>{const c=j.kind=='gold seam'?'#ffc400':j.kind=='crevice'?'#a0a0a0':j.kind=='dark gap'?'#e8e8e8':'#7aa';
 const e=el('polyline',{points:pts(j.path),fill:'none',stroke:c,'stroke-width':2.2,'stroke-opacity':.9},g.seams);e.onclick=ev=>{ev.stopPropagation();show(j.id)};byId[j.id]={t:'seam',o:j};
 if(j.flag){el('polyline',{points:pts(j.path),fill:'none',stroke:'#ff3b2f','stroke-width':6,'stroke-opacity':.55},g.flags).onclick=ev=>{ev.stopPropagation();show(j.id)}}});
D.fissures.forEach(f=>{const e=el('polyline',{points:pts(f.path),fill:'none',stroke:'#ff4040','stroke-width':4},g.fiss);e.onclick=ev=>{ev.stopPropagation();show(f.id)};byId[f.id]={t:'fissure',o:f}});
const c=D.counts;document.getElementById('sum').textContent=`${c.stones} stones · ${c.seams} seams · ${c.fissures} fissures · ${c.open_edges||0} open paths · ${c.uncertain_stones||0} uncertain · ${c.seams_flagged_too_wide} seams flagged`+(D.rcounts?` · ${D.rcounts.regions} regions`:'');
const tog=(id,k)=>{const f=()=>g[k].style.display=document.getElementById(id).checked?'':'none';document.getElementById(id).onchange=f;f()};
tog('lStones','stones');tog('lSeams','seams');tog('lFiss','fiss');tog('lOpen','open');tog('lCracks','cracks');tog('lRegions','regions');tog('lFlag','flags');
let S=1,X=0,Y=0;const apply=()=>stage.style.transform=`translate(${X}px,${Y}px) scale(${S})`;
function fit(){const r=view.getBoundingClientRect();S=Math.min(r.width/2752,r.height/1536);X=(r.width-2752*S)/2;Y=(r.height-1536*S)/2;apply()}
view.addEventListener('wheel',e=>{e.preventDefault();const r=view.getBoundingClientRect(),mx=e.clientX-r.left,my=e.clientY-r.top,f=e.deltaY<0?1.2:1/1.2;X=mx-(mx-X)*f;Y=my-(my-Y)*f;S*=f;apply()},{passive:false});
let dr=null;view.onmousedown=e=>{dr=[e.clientX-X,e.clientY-Y,e.clientX,e.clientY];view.classList.add('drag')};
window.onmouseup=()=>{dr=null;view.classList.remove('drag')};window.onmousemove=e=>{if(dr){X=e.clientX-dr[0];Y=e.clientY-dr[1];apply()}};
function zoomTo(b){const r=view.getBoundingClientRect(),w=Math.max(b[2]-b[0],60),h=Math.max(b[3]-b[1],60);S=Math.min(r.width/w,r.height/h)*.45;X=r.width/2-S*(b[0]+b[2])/2;Y=r.height/2-S*(b[1]+b[3])/2;apply()}
const bb=a=>{let x0=1e9,y0=1e9,x1=-1e9,y1=-1e9;a.forEach(p=>{x0=Math.min(x0,p[0]);y0=Math.min(y0,p[1]);x1=Math.max(x1,p[0]);y1=Math.max(y1,p[1])});return[x0,y0,x1,y1]};
const rgb=a=>`rgb(${a.map(Math.round).join(',')})`,link=id=>`<a onclick="show('${id}',1)">${id}</a>`;
function show(id,zoom){const it=byId[id];if(!it)return;const o=it.o;g.sel.innerHTML='';let h='';
 if(it.t=='stone'){el('polygon',{points:pts(o.outline),fill:'none',stroke:'#fff','stroke-width':3},g.sel);const d=o.detail;
  h=`<h3 class="k">${o.id} · ${o.kind}</h3><table><tr><td>area / perimeter</td><td>${o.area_px} px / ${o.perimeter_px} px</td></tr><tr><td>bbox</td><td class="k">${o.bbox.join(', ')}</td></tr>
  <tr><td>centroid</td><td class="k">${o.centroid.join(', ')}</td></tr><tr><td>colour mean / p10 / p90</td><td><span class="sw" style="background:${rgb(d.rgb_mean)}"></span><span class="sw" style="background:${rgb(d.rgb_p10)}"></span><span class="sw" style="background:${rgb(d.rgb_p90)}"></span>${d.rgb_mean.join(', ')}</td></tr>
  <tr><td>L p10/p50/p90</td><td>${d.L_p10_p50_p90.join(' / ')}</td></tr><tr><td>chroma · texture · gloss</td><td>${d.chroma} · ${d.texture} · ${d.gloss_frac}</td></tr><tr><td>gold in face</td><td>${d.gold_frac}</td></tr>
  <tr><td>shape</td><td>solidity ${o.solidity}, axis ${o.axis_deg}°, elongation ${o.elongation}</td></tr><tr><td>cracks</td><td>${o.crack_count} lines, ${o.crack_len_px} px, density ${o.crack_density}</td></tr>
  <tr><td>relief cues</td><td>side strip ${o.relief.side_px} px · cast shadow ${o.relief.shadow_px} px</td></tr>
  <tr><td>edge support</td><td>${o.support!=null?o.support:'–'}${o.uncertain?' <span class=flag>uncertain</span>':''}</td></tr>
  <tr><td>occlusion</td><td>${o.occlusion?(o.occlusion.occluded?('by '+(o.occlusion.by.join(', ')||'a prop')):'none')+(o.occlusion.frame_cut?' · cut by frame':''):'–'}</td></tr>
  <tr><td>open paths</td><td>${(o.open_edges||[]).map(e=>e.why+' ('+e.path.length+' pts)').join(', ')||'none'}</td></tr>${o.plan?`<tr><td>plan</td><td class="k">${JSON.stringify(o.plan)}</td></tr>`:''}
  <tr><td>seams</td><td>${o.seams.map(j=>{const s=byId[j].o;return `${link(j)} ${s.kind} ${s.median_px}px${s.flag?' <span class=flag>⚑</span>':''}`}).join('<br>')||'none'}</td></tr></table>`;zoom&&zoomTo(o.bbox)}
 else if(it.t=='seam'){el('polyline',{points:pts(o.path),fill:'none',stroke:'#fff','stroke-width':4},g.sel);
  h=`<h3 class="k">${o.id} · ${o.kind}</h3><table><tr><td>between</td><td>${o.between.map(link).join(' · ')}</td></tr><tr><td>traced width median (min–max)</td><td>${o.median_px} px (${o.min_px}–${o.max_px})</td></tr>
  <tr><td>art width median</td><td>${o.art_median_px} px</td></tr>${o.flag?`<tr><td>flag</td><td class="flag">${o.flag}</td></tr>`:''}<tr><td>samples</td><td class="k">${o.widths_px.join(' ')}</td></tr><tr><td>art samples</td><td class="k">${o.art_widths_px.map(v=>v==null?'–':v).join(' ')}</td></tr></table>`;zoom&&zoomTo(bb(o.path))}
 else if(it.t=='fissure'){el('polyline',{points:pts(o.path),fill:'none',stroke:'#fff','stroke-width':5},g.sel);
  h=`<h3 class="k">${o.id} · ${o.kind}</h3><table><tr><td>length</td><td>${o.length_px.toFixed(1)} px</td></tr><tr><td>width</td><td>${o.width_px} px</td></tr><tr><td>bbox</td><td class="k">${o.bbox.join(', ')}</td></tr></table>`;zoom&&zoomTo(o.bbox)}
 else{(o.outline||[]).forEach(p=>el('polygon',{points:pts(p),fill:'none',stroke:'#fff','stroke-width':3},g.sel));
  h=`<h3 class="k">${o.id} · ${o.class}</h3><table><tr><td>name</td><td>${o.name}</td></tr><tr><td>area</td><td>${o.area_px} px</td></tr><tr><td>colour mean</td><td><span class="sw" style="background:${rgb(o.rgb_mean)}"></span>${o.rgb_mean.join(', ')}</td></tr>
  <tr><td>bbox</td><td class="k">${o.bbox.join(', ')}</td></tr>${o.stone?`<tr><td>stone</td><td>${link(o.stone)}</td></tr>`:''}${o.plan?`<tr><td>plan</td><td class="k">${JSON.stringify(o.plan)}</td></tr>`:''}</table>`;zoom&&zoomTo(o.bbox)}
 document.getElementById('info').innerHTML=h}
window.show=show;view.onclick=()=>{};document.getElementById('fit').onclick=fit;
document.getElementById('go').onclick=()=>show(document.getElementById('q').value.trim().toUpperCase(),1);
document.getElementById('q').onkeydown=e=>{if(e.key=='Enter')document.getElementById('go').click()};
const flags=D.seams.filter(j=>j.flag);let fi=-1;document.getElementById('nextFlag').onclick=()=>{if(!flags.length)return;fi=(fi+1)%flags.length;show(flags[fi].id,1)};
window.onresize=fit;fit();</script></body></html>'''
open(os.path.join(F, 'Inspect.html'), 'w').write(HTML.replace('__DATA__', json.dumps(data, separators=(',', ':'))))
print('Inspect.html', os.path.getsize(os.path.join(F, 'Inspect.html')) // 1024, 'KB')
