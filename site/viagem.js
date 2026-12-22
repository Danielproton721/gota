// A viagem: a rolagem da página conduz uma câmera por dentro do Gota.
// O vidro é o mesmo do app (campo de distância + Snell + dispersão), portado do HLSL para WebGL 2.
(() => {
'use strict';
const VS = `#version 300 es
in vec2 a; void main(){ gl_Position=vec4(a,0.,1.); }`;
const FS = `#version 300 es
precision highp float; precision highp sampler2D;
uniform vec2 R; uniform float E, T;
uniform vec4 P;            // origem do mundo na tela (x,y), zoom do papel de parede, zoom dos widgets
uniform vec4 H;            // contraste das listras fora e dentro da gota, início e fim do escuro do topo
uniform vec4 G; uniform vec2 Z;   // gota do topo: x, y, tamanho, quanto já entramos nela; esticada
uniform vec4 W[4], K[4];   // widgets: centro, meia largura e altura; raio no Liquid, raio no Vista, presença, expoente do canto
uniform vec3 D;            // relógio: peso dos dígitos, bisel, união entre widgets
uniform vec3 V;            // troca de tema: centro e raio da onda
uniform vec3 B[8];         // bolhas
uniform float A[6];        // desfoque, opacidade, refração, prisma, luz, sombra
uniform sampler2D sdf;
out vec4 cor;
float gT = 0.;

float listra(vec2 p, float k){ float u=p.y*.9359+p.x*.3523+38.*sin(p.x*.0038+T*.30)+17.*sin(p.y*.0067-T*.2); float v=abs(fract(u/120.)-.5)*120.; return 1.-smoothstep(30.7-k,30.7+k,v); }
vec3 campoVerde(vec2 q, float b){
  float y=q.y/860.+.5, x=q.x/1500.+.5, s=.0016+.055*b;
  vec3 c=mix(vec3(.36,.62,.74),vec3(.94,.95,.90),clamp(y*1.55,0.,1.));
  float n=.5+.5*sin(x*7.+y*9.+1.8*sin(x*3.1+T*.05))*cos(y*17.-x*4.); c=mix(c,vec3(1.),.5*smoothstep(.62,1.,n)*smoothstep(.5,.1,y));
  float h1=.64+.045*sin(x*4.6+1.)+.014*sin(x*11.+2.), h2=.73+.075*sin(x*3.4+2.9)+.02*sin(x*9.), h3=.90+.05*sin(x*4.1+5.2);
  c=mix(c,vec3(.50,.68,.46),smoothstep(h1-s,h1+s,y));
  c=mix(c,mix(vec3(.50,.70,.24),vec3(.20,.44,.12),clamp((y-h2)*3.,0.,1.)),smoothstep(h2-s,h2+s,y));
  return mix(c,mix(vec3(.42,.66,.16),vec3(.12,.32,.08),clamp((y-h3)*5.,0.,1.)),smoothstep(h3-s,h3+s,y)); }
vec3 cena(vec2 p, float b, float dentro){
  vec2 q=(p-P.xy)/P.z;
  if(gT>.5) return campoVerde(q,b);
  float l=listra(q,.8*E/P.z+36.*b), forte=mix(H.x,H.y,dentro);
  float g=1.-.34*clamp(p.y/R.y,0.,1.)*(1.-smoothstep(.45,.9,forte));
  float claro=mix(1.-smoothstep(H.z,H.w,p.y),1.,dentro);
  return vec3(.042+forte*g*l*claro); }

float gota(vec2 p){ float r1=.43,r2=.035,h=.80; vec2 q=vec2(abs(p.x),.20-p.y); float b=(r1-r2)/h,a=sqrt(1.-b*b),k=-q.x*b+q.y*a; return k<0.?length(q)-r1:k>a*h?length(q-vec2(0.,h))-r2:q.x*a+q.y*b-r1; }
float caixa(vec2 p, vec2 h, float r, float n){ r=min(r,min(h.x,h.y)); vec2 q=abs(p)-h+r; if(q.x>0.&&q.y>0.) return pow(pow(q.x,n)+pow(q.y,n),1./n)-r; return max(q.x,q.y)-r; }
float digitos(vec2 p){ vec2 h=vec2(260.,112.), c=clamp(p,-h+1.,h-1.); return texture(sdf,c/h*.5+.5).r+length(p-c); }
void junta(inout vec2 r, float d, float bz, float k){ if(k<.01){ if(d<r.x) r=vec2(d,bz); return; } float h=clamp(.5+.5*(r.x-d)/k,0.,1.); r=vec2(mix(r.x,d,h)-k*h*(1.-h),mix(r.y,bz,h)); }
float ultimo;              // distância só dos widgets, para saber onde começa a bolha
vec2 forma(vec2 p){
  vec2 r=vec2(1e5,20.);
  if(G.z>.5){ vec2 q=(p-G.xy)/(G.z*Z); r=vec2(gota(q)*G.z*min(Z.x,Z.y),clamp(-gota(vec2(0.,q.y)),.03,.40)*G.z); }
  for(int i=0;i<4;i++){ if(K[i].z<.02) continue; vec2 q=p-W[i].xy; float d=caixa(q,W[i].zw,mix(K[i].x,K[i].y,gT),K[i].w), bz=30.*P.w;
    if(i==0&&D.x>.001){ d=mix(d,digitos(q/P.w)*P.w,D.x); bz=mix(bz,D.y,D.x); }
    junta(r,d,bz,D.z); }
  ultimo=r.x;
  for(int i=0;i<8;i++){ if(B[i].z<.5) continue; junta(r,length(p-B[i].xy)-B[i].z,max(B[i].z,1.),min(40.,B[i].z*1.6)); }
  return r; }
vec3 espectro(float w){ vec3 c=(w-vec3(.14,.47,.80))/.21; return exp(-c*c); }

vec3 vista(vec3 m, vec2 p, float t){
  int o=0; float melhor=1e5; for(int i=0;i<4;i++){ if(K[i].z<.02) continue; vec2 q=abs(p-W[i].xy)-W[i].zw; float d=max(q.x,q.y); if(d<melhor){ melhor=d; o=i; } }
  vec2 u=clamp((p-W[o].xy)/max(W[o].zw,1.),-1.15,1.15); float e=P.w;
  m=mix(vec3(dot(m,vec3(.3,.59,.11))),m,1.35); m=mix(m,vec3(.05,.15,.20),.46);
  m+=vec3(.05,.42,.34)*exp(-pow((u.y*.5+.5-.74-.06*sin(u.x*2.4+T*.5))/.15,2.))*.42;
  float dg=u.x*.9-u.y*.45, ct=-.06-.13*u.x*u.x;
  m+=(smoothstep(.10,.16,dg)-smoothstep(.34,.42,dg))*.055+(smoothstep(.50,.53,dg)-smoothstep(.60,.66,dg))*.045;
  m=mix(m,vec3(1.),(1.-smoothstep(ct-.012,ct+.012,u.y))*mix(.10,.36,clamp((ct-u.y)/(1.+ct),0.,1.)));
  m=mix(m,vec3(.02,.05,.08),.62*(1.-smoothstep(.5*e,1.9*e,t)));
  return mix(m,vec3(1.),.5*smoothstep(.7*e,2.*e,t)*(1.-smoothstep(2.*e,3.4*e,t))); }

void main(){
  vec2 p=vec2(gl_FragCoord.x,-gl_FragCoord.y)*E+vec2(0.,R.y); vec3 extra=vec3(0.);
  if(V.z>.5){              // a frente da onda é uma lente: puxa a imagem e abre a luz
    vec2 k=p-V.xy; float l=length(k)+1e-4, g=atan(k.y,k.x), dv=l-V.z*(1.+.012*sin(g*5.+T*2.)+.008*sin(g*9.-T*3.));
    gT=step(dv,0.); float v=clamp(1.+dv/90.,0.,1.)*step(dv,0.); p-=k/l*v*v*v*70.;
    float x=-dv/34.; extra=espectro((x-.05)/.9)*smoothstep(0.,.08,x)*(1.-smoothstep(.7,1.1,x))*.55+exp(-pow(dv/1.6,2.))*.8;
    if(dv>0.) extra-=.30*exp(-dv/26.);
  }
  vec2 f=forma(p); float d=f.x, bz=f.y, mb=G.z>.5?0.:smoothstep(-5.*P.w,5.*P.w,ultimo-min(d+2.,0.)), gg=G.z>.5?1.:0.;
  vec3 c=cena(p,0.,0.);
  if(d>-1.){ vec2 s=gg>.5?forma(p-vec2(G.z*.035,G.z*.075)*(1.-G.w)):forma(p-vec2(0.,9.*P.w));
    float forca=gg>.5?.62*(1.-smoothstep(H.z*1.15,H.w*1.08,p.y))*(1.-G.w):A[5]*mix(.42,.5,gT); c*=1.-forca*exp(-max(s.x,0.)/(gg>.5?G.z*.10:16.*P.w)); }
  float cob=clamp(.5-d/E,0.,1.);
  if(cob>0.){
    float e=1.25*max(E,.8); vec2 g=vec2(forma(p+vec2(e,0.)).x-forma(p-vec2(e,0.)).x,forma(p+vec2(0.,e)).x-forma(p-vec2(0.,e)).x); g/=length(g)+1e-5;
    bool lisa=gg>.5||mb>.5;
    float t=max(-d,0.), v=clamp(1.-t/bz,0.,1.), h=pow(max(1.-v*v*v*v,1e-4),.25), canto=2.*abs(g.x*g.y), l=-(g.x*.55+g.y*.83), l1=pow(max(l,0.),2.2), l2=pow(max(-l,0.),2.4);
    float tv=gT*(1.-mb)*(1.-gg), inc=(lisa?pow(v,2.2):v*v*v)/max(h*h*h,.05), sn=inc/sqrt(1.+inc*inc);
    float prof=lisa?bz*(1.+.95*h):bz*(.70+.85*h)*A[2]*(1.-tv), disp=lisa?.34:(.20+.46*canto)*A[3], b=lisa?.01:mix(A[0]*(.35+.65*(1.-v)),1.,tv);
    vec3 som=vec3(0.), pe=vec3(0.); float j=fract(52.98*fract(dot(gl_FragCoord.xy,vec2(.0671,.00584))));
    int N=v<.004||prof<.01?1:12;
    for(int i=0;i<N;i++){ float w=(float(i)+j)/float(N), n=1.38+disp*(w-.35), z=tan(asin(sn)-asin(sn/n))*prof; vec3 q=N==1?vec3(1.):espectro(w); som+=cena(p-g*z,b,gg)*q; pe+=q; }
    vec3 o=som/pe, bolha=o, corpo=o;
    if(lisa||mb>0.){
      float esc=gg>.5?G.z:bz*1.6, u=t/esc, some=1.-G.w*gg; bolha=mix(o,o*.93+.05,some); bolha*=1.-.50*exp(-u/.05)*(1.-.9*l2); bolha+=espectro((u-.012)/.12)*(l2*.62+l1*.10);
      bolha+=exp(-pow(t/1.5,2.))*(.25+.7*l2+.6*l1)+exp(-u/.10)*.28*l2;
      if(gg>.5){ vec2 k=(p-G.xy)/(G.z*Z)-vec2(-.17,.06); k=vec2(k.x*.8776+k.y*.4794,(k.y*.8776-k.x*.4794)*.5); bolha+=(1.-smoothstep(.55,1.,length(k)/.088))*pow(some,3.); }
      for(int i=0;i<8;i++){ if(B[i].z<.5) continue; bolha+=.8*(1.-smoothstep(.10,.30,length((p-B[i].xy)/B[i].z-vec2(-.34,-.42)))); }
    }
    if(!lisa||mb<1.){
      float x=1.-v; vec3 a=mix(o,vec3(.07,.07,.09),.30*(.4+.6*x)); a=mix(a,vec3(.105,.105,.115),A[1]);
      a+=A[4]*(exp(-pow(t/(1.3*max(P.w,.8)),2.))*(.22+.9*l1+.7*l2)+exp(-t/(9.*P.w))*(.04+.12*l1+.16*l2));
      if(D.x>.5) a+=.035;
      float q14=pow(canto,1.4), fx=(t-.8)/(bz*mix(.22,.40,q14));
      a+=A[3]*espectro(fx)*smoothstep(0.,.12,fx)*(.05+q14*(.30+.5*l1+.6*l2)); corpo=mix(a,vista(o,p,t),tv);
    }
    c=mix(c,clamp(mix(corpo,bolha,max(mb,gg)),0.,1.),cob);
  }
  cor=vec4(clamp(c+extra,0.,1.)+(fract(52.98*fract(dot(gl_FragCoord.xy,vec2(.0671,.00584))))-.5)/255.,1.);
}`;

// ---------- conteúdo dos widgets: as mesmas coordenadas do app, em SVG ----------
const PESO = [400, 600, 700], LADO = { m: 'middle', e: 'start', d: 'end' }, SUAVE = .74;
const txt = (s, x, y, t, p, l, c = '#fff', o = 1) => `<text x="${x}" y="${y}" font-size="${t}" font-weight="${PESO[p]}" text-anchor="${LADO[l]}" fill="${c}" fill-opacity="${o}">${s}</text>`;
const circ = (x, y, r, c = '#fff', o = 1) => `<circle cx="${x}" cy="${y}" r="${r}" fill="${c}" fill-opacity="${o}"/>`;
const ret = (x, y, w, h, r, c = '#fff', o = 1) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${c}" fill-opacity="${o}"/>`;
const tri = (x, y, t, d, c = '#fff') => { const r = t * .13, h = t / 2 - r * 1.2, l = (t * .42 - r) * d; return `<path d="M${x - l} ${y - h}L${x + l} ${y}L${x - l} ${y + h}Z" fill="${c}" stroke="${c}" stroke-width="${2 * r}" stroke-linejoin="round"/>`; };
const anel = (x, y, f, c) => { const v = 2 * Math.PI * 32; return `<circle cx="${x}" cy="${y}" r="32" fill="none" stroke="#fff" stroke-opacity=".2" stroke-width="7"/><circle cx="${x}" cy="${y}" r="32" fill="none" stroke="${c}" stroke-width="7" stroke-linecap="round" stroke-dasharray="${v * f} ${v}" transform="rotate(-90 ${x} ${y})"/>`; };
const DIAS = ['Domingo', 'Segunda-feira', 'Terça-feira', 'Quarta-feira', 'Quinta-feira', 'Sexta-feira', 'Sábado'], MESES = ['janeiro', 'fevereiro', 'março', 'abril', 'maio', 'junho', 'julho', 'agosto', 'setembro', 'outubro', 'novembro', 'dezembro'];
const TEMA = [{ dia: '#ff8378', hoje: '#ff5247', sobre: '#fff', a: ['#fff', '#fff', '#fff', '#fff'], cheia: '#fff' }, { dia: '#ffb43c', hoje: '#ffb43c', sobre: '#2a1800', a: ['#9be84a', '#45d0f5', '#ffb43c', '#5fe3b4'], cheia: '#45d0f5' }];
const hora = d => `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`, data = d => `${DIAS[d.getDay()]}, ${d.getDate()} de ${MESES[d.getMonth()]}`;
const gotaSvg = (x, y, l, r) => ret(x, y, l, l, r, '#121212') + `<path transform="translate(${x + l / 2} ${y + l * .13}) scale(${l * .0072})" d="M0 0C4 0 7 6 15 22C25 41 34 53 34 68A34 34 0 0 1 -34 68C-34 53 -25 41 -15 22C-7 6 -4 0 0 0Z" fill="#f0f0f0"/>`;
const botoes = b => { const [a, c, d] = b, k = (c[2] - 3) / 21; let s = ''; for (const [x, y, q] of [[a[0], a[1], -1], [d[0], d[1], 1]]) s += tri(x - 5.5 * q, y, 15, q) + tri(x + 5.5 * q, y, 15, q); return s + circ(c[0], c[1], c[2] - 3) + ret(c[0] - 6.5 * k, c[1] - 8 * k, 4.5 * k, 16 * k, 1.6, '#1d1d1f') + ret(c[0] + 2 * k, c[1] - 8 * k, 4.5 * k, 16 * k, 1.6, '#1d1d1f'); };
const F = 74 / 212, trilho = (x, y, l, c) => ret(x, y, l, 4, 2, '#fff', .2) + ret(x, y, l * F, 4, 2, c);
// [widget, estilo, largura, altura, desenho(tema, data)]
const PECAS = [
  [0, 0, 520, 224, (t, d) => txt(data(d), 260, 27, 20, 1, 'm')],
  [0, 1, 330, 156, (t, d) => txt(hora(d), 165, 88, 82, 2, 'm') + txt(data(d), 165, 124, 16, 1, 'm')],
  [0, 2, 224, 224, (t, d) => { let s = ''; for (let i = 0; i < 60; i++) { const g = i / 30 * Math.PI, h = i % 5 === 0, a = h ? 82 : 87; s += `<line x1="${112 + Math.sin(g) * a}" y1="${112 - Math.cos(g) * a}" x2="${112 + Math.sin(g) * 90}" y2="${112 - Math.cos(g) * 90}" stroke="#fff" stroke-opacity="${h ? 1 : SUAVE}" stroke-width="${h ? 3 : 1.2}" stroke-linecap="round"/>`; }
    for (const [n, x, y] of [[12, 112, 52], [3, 179, 119], [6, 112, 186], [9, 45, 119]]) s += txt(n, x, y, 20, 1, 'm'); s += txt(`${DIAS[d.getDay()].slice(0, 3).toLowerCase()} ${d.getDate()}`, 112, 153, 13.5, 1, 'm');
    const p = (c, a, b, w, k) => `<line data-p="${c}" x1="112" y1="${112 + a}" x2="112" y2="${112 - b}" stroke="${k}" stroke-width="${w}" stroke-linecap="round"/>`;
    return s + p('h', 10, 46, 6.8, '#fff') + p('m', 12, 70, 4.8, '#fff') + p('s', 18, 80, 1.8, t.hoje) + circ(112, 112, 5, t.hoje) + circ(112, 112, 2, '#202830'); }],
  [1, 0, 380, 188, (t, d) => { let s = txt(DIAS[d.getDay()].split('-')[0], 24, 42, 17, 1, 'e', t.dia) + txt(d.getDate(), 21, 113, 78, 2, 'e') + txt(MESES[d.getMonth()].replace(/^./, c => c.toUpperCase()), 24, 142, 16, 1, 'e') + txt(d.getFullYear(), 24, 162, 13, 0, 'e', '#fff', SUAVE);
    [...'DSTQQSS'].forEach((c, i) => s += txt(c, 164 + i * 28.5, 33, 12, 1, 'm', '#fff', SUAVE)); const n = new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate(), p = new Date(d.getFullYear(), d.getMonth(), 1).getDay(), alt = 138 / Math.max(5, Math.ceil((p + n) / 7));
    for (let i = 1; i <= n; i++) { const k = p + i - 1, x = 164 + k % 7 * 28.5, y = 58 + Math.floor(k / 7) * alt, h = i === d.getDate(); if (h) s += circ(x, y - 4.6, 12, t.hoje); s += txt(i, x, y, 13, h ? 1 : 0, 'm', h ? t.sobre : '#fff', !h && (k % 7 === 0 || k % 7 === 6) ? SUAVE : 1); } return s; }],
  [2, 0, 380, 168, t => [[.07, 'Processador', '46 °C', 0], [.12, 'Placa de vídeo', '51 °C', 3], [.46, 'Memória', '7,3 GB', 1]].map(([f, n, s, c], i) => { const x = 72 + i * 118; return anel(x, 49, f, t.a[c]) + txt(Math.round(f * 100) + '%', x, 55, 16, 1, 'm') + txt(n, x, 102, 13.5, 1, 'm') + txt(s, x, 118, 12, 0, 'm', '#fff', SUAVE); }).join('') + txt('Disco C:', 20, 142, 13, 1, 'e') + txt('187 GB livres', 360, 142, 12, 0, 'd', '#fff', SUAVE) + ret(20, 149, 340, 5, 2.5, '#fff', .2) + ret(20, 149, 340 * .61, 5, 2.5, t.a[2])],
  [3, 0, 380, 176, t => gotaSvg(20, 20, 68, 14) + txt('Chuva na janela', 104, 49, 17, 1, 'e') + txt('Maré Alta', 104, 70, 13.5, 0, 'e', '#fff', SUAVE) + trilho(20, 102, 340, t.cheia) + ret(20 + 332 * F - 6, 99, 20, 10, 5) + txt('1:14', 20, 128, 12, 0, 'e', '#fff', SUAVE) + txt('3:32', 360, 128, 12, 0, 'd', '#fff', SUAVE) + botoes([[136, 142, 20], [190, 142, 24], [244, 142, 20]])],
  [3, 1, 380, 88, t => gotaSvg(16, 16, 56, 14) + txt('Chuva na janela', 86, 37, 15, 1, 'e') + txt('Maré Alta', 86, 55, 12.5, 0, 'e', '#fff', SUAVE) + trilho(86, 65, 144, t.cheia) + botoes([[258, 44, 18], [302, 44, 22], [346, 44, 18]])],
  [3, 2, 248, 350, t => gotaSvg(20, 20, 208, 18) + txt('Chuva na janela', 124, 253, 17, 1, 'm') + txt('Maré Alta', 124, 272, 13.5, 0, 'm', '#fff', SUAVE) + trilho(20, 283, 208, t.cheia) + botoes([[66, 315, 20], [124, 315, 26], [182, 315, 20]])],
];

// campo de distância dos dígitos, igual ao do app: transformada exata (Felzenszwalb) e um leve derretido
const DW = 520, DH = 224;
function edt(g, w, h) {
  const n = Math.max(w, h), v = new Int32Array(n), z = new Float64Array(n + 1), l = new Float64Array(n), um = (le, poe, m) => { for (let q = 0; q < m; q++) l[q] = le(q); let k = 0; v[0] = 0; z[0] = -1e20; z[1] = 1e20;
    for (let q = 1; q < m; q++) { let s; do { const r = v[k]; s = (l[q] + q * q - l[r] - r * r) / (2 * q - 2 * r); } while (s <= z[k] && --k > -1); k++; v[k] = q; z[k] = s; z[k + 1] = 1e20; } k = 0; for (let q = 0; q < m; q++) { while (z[k + 1] < q) k++; const r = q - v[k]; poe(q, r * r + l[v[k]]); } };
  for (let x = 0; x < w; x++) um(y => g[y * w + x], (y, a) => g[y * w + x] = a, h); for (let y = 0; y < h; y++) um(x => g[y * w + x], (x, a) => g[y * w + x] = a, w);
}
function sdfHora(s) {
  const c = document.createElement('canvas'); c.width = DW; c.height = DH; const x = c.getContext('2d', { willReadFrequently: true }), t = 176; x.font = `600 ${t}px "Segoe UI Variable Display","Segoe UI",system-ui,sans-serif`; x.textAlign = 'center'; x.fillStyle = '#fff';
  const cel = x.measureText('0').width, dois = cel * .52; let px = (DW - [...s].reduce((a, k) => a + (k === ':' ? dois : cel), 0)) / 2; for (const k of s) { const l = k === ':' ? dois : cel; x.fillText(k, px + l / 2, DH / 2 + t * .355 - (k === ':' ? t * .06 : 0)); px += l; }
  const im = x.getImageData(0, 0, DW, DH).data, n = DW * DH, f = new Float64Array(n), d = new Float64Array(n); for (let i = 0; i < n; i++) { const a = im[i * 4 + 3] / 255; f[i] = a >= 1 ? 0 : a <= 0 ? 1e12 : Math.max(.5 - a, 0) ** 2; d[i] = a <= 0 ? 0 : a >= 1 ? 1e12 : Math.max(a - .5, 0) ** 2; }
  edt(f, DW, DH); edt(d, DW, DH); let a = new Float32Array(n), b = new Float32Array(n); for (let i = 0; i < n; i++) a[i] = Math.sqrt(f[i]) - Math.sqrt(d[i]);
  for (let k = 0; k < 3; k++) { for (let y = 0; y < DH; y++) for (let x = 0; x < DW; x++) { const i = y * DW; b[i + x] = (a[i + Math.max(x - 1, 0)] + 2 * a[i + x] + a[i + Math.min(x + 1, DW - 1)]) / 4; } for (let y = 0; y < DH; y++) for (let x = 0; x < DW; x++) a[y * DW + x] = (b[Math.max(y - 1, 0) * DW + x] + 2 * b[y * DW + x] + b[Math.min(y + 1, DH - 1) * DW + x]) / 4; }
  return a;
}

// ---------- roteiro ----------
const lim = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), mix = (a, b, t) => a + (b - a) * t;
const suave = t => t * t * t * (t * (6 * t - 15) + 10), sai = t => 1 - (1 - t) ** 3;
const r = (s, a, b) => suave(lim((s - a) / (b - a))), rl = (s, a, b) => lim((s - a) / (b - a));
const FIM = 12.2, VH = .8;            // duração da viagem em cenas; cada cena vale 0,8 tela de rolagem
const MARCAS = { estilos: 3.95, temas: 9.98 };
const TR = [[260, 112], [165, 78], [104, 104]], TP = [[190, 88], [190, 44], [124, 175]];

function monta(raiz) {
  const $ = s => raiz.querySelector(s), tela = $('canvas'), gl = tela.getContext('webgl2', { antialias: false, alpha: false, powerPreference: 'high-performance' }); if (!gl) return false;
  const faz = (t, s) => { const o = gl.createShader(t); gl.shaderSource(o, s); gl.compileShader(o); if (!gl.getShaderParameter(o, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(o)); return o; };
  const p = gl.createProgram(); gl.attachShader(p, faz(gl.VERTEX_SHADER, VS)); gl.attachShader(p, faz(gl.FRAGMENT_SHADER, FS)); gl.bindAttribLocation(p, 0, 'a'); gl.linkProgram(p); if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p));
  gl.useProgram(p); gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW); gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  const u = {}; for (const n of ['R', 'E', 'T', 'P', 'H', 'G', 'Z', 'W', 'K', 'D', 'V', 'B', 'A']) u[n] = gl.getUniformLocation(p, n);
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture()); for (const [a, b] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, a, b);

  // conteúdo: uma camada por tema; a do Vista é revelada pela onda
  const camadas = [$('.cont.l'), $('.cont.v')], pecas = [];
  camadas.forEach((c, t) => PECAS.forEach(([w, e, l, a, f]) => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', `0 0 ${l} ${a}`); s.setAttribute('width', l * 2); s.setAttribute('height', a * 2); c.append(s); pecas.push({ s, w, e, l, a, f, t, op: -1 }); }));
  const relogio = $('.bandeja time'); let minuto = -1;
  const escreve = () => { const d = new Date(); if (d.getMinutes() === minuto) return; minuto = d.getMinutes(); for (const q of pecas) { q.s.innerHTML = q.f(TEMA[q.t], d); q.pont = [...q.s.querySelectorAll('[data-p]')]; }
    relogio.innerHTML = `${hora(d)}<br>${d.toLocaleDateString('pt-BR')}`; gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1); gl.texImage2D(gl.TEXTURE_2D, 0, gl.R16F, DW, DH, 0, gl.RED, gl.FLOAT, sdfHora(hora(d))); };
  escreve();

  const painel = $('.painel'), linhas = [...painel.querySelectorAll('.barra')].map(b => ({ b, n: b.querySelector('b'), o: b.querySelector('output') })), sel = painel.querySelector('.seletor'), abas = [...sel.querySelectorAll('span')];
  const cursor = $('.cursor'), legendas = [...raiz.querySelectorAll('.fala')], chamada = $('.chamada'), quadroTela = $('.tela'), barraWin = $('.bandeja'), itens = n => [...raiz.querySelectorAll(`[data-lista=${n}] li`)], lR = itens('relogio'), lP = itens('player'), dica = $('.role');
  const o = { w: 1, h: 1, esc: 1, max: 1.5, pan: {}, retrato: false,
    mede() { const q = raiz.querySelector('.fixo'); this.w = q.clientWidth; this.h = q.clientHeight; this.retrato = this.w < 820 || this.w < this.h * .95; const k = Math.min(devicePixelRatio || 1, this.max); tela.width = Math.max(1, Math.round(this.w * k)); tela.height = Math.max(1, Math.round(this.h * k)); this.esc = this.w / tela.width; gl.viewport(0, 0, tela.width, tela.height); raiz.classList.toggle('retrato', this.retrato);
      const c = e => { let x = 0, y = 0, w = e.offsetWidth, h = e.offsetHeight; while (e && e !== painel) { x += e.offsetLeft; y += e.offsetTop; e = e.offsetParent; } return [x, y, w, h]; }; this.pan = { x: painel.offsetLeft, y: painel.offsetTop, w: painel.offsetWidth, h: painel.offsetHeight, barras: linhas.map(l => c(l.b.querySelector('u'))), vista: c(abas[1]) }; const g = $('.bandeja .gotinha'); this.tray = [g.offsetLeft + barraWin.offsetLeft + g.offsetWidth / 2, barraWin.offsetTop + barraWin.offsetHeight / 2]; } };
  new ResizeObserver(() => o.mede()).observe($('.fixo')); o.mede();

  // ---------- estado a partir da rolagem ----------
  const W = new Float32Array(16), K = new Float32Array(16), A = new Float32Array(6), B = new Float32Array(24);
  let bolhas = [], alvo = 0, s = 0, v = 0, mx = 0, my = 0, px = 0, py = 0, ult = 0, antes = [], casaX = 0, casaY = 0;
  const gx = { x: 0, v: 0 }, gy = { x: -400, v: 0 }, ex = { x: 1, v: 0 }, ey = { x: 1, v: 0 }, puxa = [0, 1, 2, 3].map(() => ({ x: { x: 0, v: 0 }, y: { x: 0, v: 0 } })); let pega = null, espera = 1.2, tam = 1, ultimoW = [];
  const passo = (m, a, resp, am, dt) => { const w = 6.2832 / resp; for (let i = 0; i < 3; i++) { m.v += (w * w * (a - m.x) - 2 * am * w * m.v) * dt / 3; m.x += m.v * dt / 3; } };
  const solta = (x, y, vx, vy, raio) => { if (bolhas.length < 8) bolhas.push({ x, y, vx, vy, r: .6, alvo: raio, idade: 0, vida: 1.8 + Math.random() * 2, f: Math.random() * 6 }); };
  const jorro = (x, y, n, k = 1) => { for (let i = 0; i < n; i++) { const a = Math.random() * 6.28, q = 40 + Math.random() * 150; solta(x, y, Math.cos(a) * q, Math.sin(a) * q - 40, (6 + Math.random() * 15) * k); } };

  // onde cada widget mora, em unidades do app
  const casa = () => o.retrato ? [[0, -320], [0, -94], [0, 104], [0, 296]] : [[0, -150], [-400, 134], [0, 124], [400, 128]];
  const solto = () => o.retrato ? [30, -116] : [-452, 52];
  function camera(s) {
    const { w, h, retrato: q } = o, mesa = q ? { x: 0, y: 0, z: Math.min(w / 430, (h - 275) / 783), ax: .5, ay: 0 } : { x: 0, y: 0, z: Math.min(w / 1330, (h - 300) / 463), ax: .5, ay: 0 }; mesa.ay = q ? (100 + 405 * mesa.z) / h : (h - 98) / 2 / h;
    const c = casa(), foco = (i, larg, alt, ax, ay) => ({ x: c[i][0], y: c[i][1], z: Math.min(w * (q ? .92 : .44) / larg, h * (q ? .40 : .58) / alt), ax, ay }), lx = q ? .5 : .70;
    const rel = foco(0, 440, 224, lx, q ? .36 : .47), pla = foco(3, 380, 350, lx, q ? .37 : .48), aj = foco(1, 380, 188, q ? .5 : .37, q ? .305 : .58); aj.z = q ? Math.min(w * .84 / 380, h * .19 / 188) : Math.min(w * .42 / 380, h * .40 / 188);
    const pts = [[3.25, 3.85, rel], [5.25, 5.85, pla], [7.1, 7.75, aj], [10.15, 10.75, mesa]]; let k = { ...mesa }, foc = [0, 0, 0], rot = 0;
    // antes da mesa: a entrada pela gota traz o papel de parede de perto para longe
    pts.forEach(([a, b, d], i) => { const t = r(s, a, b), sobe = Math.sin(Math.PI * t) * (i < 3 && i > 0 ? .10 : 0); for (const n of ['x', 'y', 'ax', 'ay']) k[n] = mix(k[n], d[n], t); k.z = Math.exp(mix(Math.log(k.z), Math.log(d.z), t)) * (1 - sobe); if (i < 3) { foc = foc.map(f => f * (1 - t)); foc[i] = t; } else foc = foc.map(f => f * (1 - t)); });
    k.foc = [foc[0], foc[2], 0, foc[1]]; k.quanto = Math.max(...foc); k.mesa = mesa; return k;
  }
  function ajustes(s) { // o que o painel mostra: cantos, desfoque, opacidade, refração, prisma
    const vai = (a, b, c, d) => r(s, a, b) * (1 - r(s, c, d)); const cantos = 40 + 60 * r(s, 7.85, 8.0) - 100 * r(s, 8.0, 8.2) + 40 * r(s, 8.2, 8.32);
    return [cantos, 42, 78 * vai(8.42, 8.56, 8.58, 8.70), 100 * (1 - vai(8.80, 8.92, 8.98, 9.10)), 100 * (1 - vai(8.80, 8.92, 8.98, 9.10))];
  }

  function quadro(agora) {
    const dt = Math.min((agora - ult) / 1000 || .016, .05); ult = agora; const T = agora / 1000 % 1000; escreve();
    const passoS = 6.2832 / .30; for (let i = 0; i < 3; i++) { v += (passoS * passoS * (alvo - s) - 2 * passoS * v) * dt / 3; s += v * dt / 3; } if (Math.abs(alvo - s) < 1e-4 && Math.abs(v) < 1e-3) { s = alvo; v = 0; } s = lim(s, 0, FIM);
    px += (mx - px) * (1 - Math.exp(-dt * 5)); py += (my - py) * (1 - Math.exp(-dt * 5));
    const { w, h, retrato: q } = o, cam = camera(s), entra = lim((s - .06) / .92), porta = suave(lim((entra - .18) / .34)), naGota = s < .99, dentro = r(s, .35, 1.25);
    const z = cam.z, ox = w * cam.ax - cam.x * z - px * 10, oy = h * cam.ay - cam.y * z - py * 7;
    // papel de parede mais fundo que os widgets: anda menos que eles
    const zt = lim(w * .062, 46, 92) / 120, zp = Math.exp(mix(Math.log(zt), Math.log(Math.pow(z / cam.mesa.z, .55) * cam.mesa.z * 1.02), dentro)), fx = w * mix(.5, cam.ax, .5) - cam.x * z * .45 - px * 4, fy = h * mix(.5, cam.ay, .5) - cam.y * z * .45 - py * 3 - s * 14;

    // gota do topo
    tam = Math.min(h * .20, w * .30); casaX = w / 2; casaY = h * .295; if (!pega || pega.i >= 0) { passo(gx, 0, .6, .55, dt); passo(gy, 0, .6, .55, dt); } else { const k = Math.exp(-dt * 9); gx.v *= k; gy.v *= k; }
    const vx = Math.min(Math.abs(gx.v) / 6000, .22), vy = Math.min(Math.abs(gy.v) / 6000, .22); passo(ex, 1 + vx - vy * .6, .35, .45, dt); passo(ey, 1 + vy - vx * .6, .35, .45, dt);
    const G = tam * Math.exp(Math.pow(entra, 1.35) * Math.log(46000 / tam)), sobe = sai(lim(entra / .45)), corpoY = mix(casaY + .20 * tam, h / 2, sobe), gX = casaX + gx.x * (1 - sobe), gY = corpoY - .20 * G + (gy.x + Math.sin(T * 1.1) * 5) * (1 - sobe);

    // widgets
    const c = casa(), n = solto(), est = ajustes(s), arr = r(s, 2.62, 2.98), enc = r(s, 3.05, 3.16), uniao = s > 2.2 ? 36 * r(s, 2.55, 2.7) * (1 - r(s, 3.04, 3.16)) : 46 * (1 - r(s, 1.95, 2.15));
    c[1] = o.retrato ? [mix(mix(n[0], 0, arr), c[1][0], enc), mix(mix(n[1], -76, arr), c[1][1], enc)] : [mix(mix(n[0], -382, arr), c[1][0], enc), mix(mix(n[1], 140, arr), c[1][1], enc)];
    const e1 = r(s, 4.35, 4.62), e2 = r(s, 4.82, 5.08), p1 = r(s, 6.12, 6.36), p2 = r(s, 6.56, 6.82), pv = r(s, 7.12, 7.5), pr = [(1 - p1) + pv, p1 * (1 - p2), p2 * (1 - pv)], rp = [1 - e1, e1 * (1 - e2), e2];
    const some = [0, .16, 0, .32].map((a, i) => i === 0 ? 1 : 1 - r(s, 10.98 + [0, .17, 0, .34][i], 11.10 + [0, .17, 0, .34][i]) * (1 - r(s, 11.62 + i * .05, 11.80 + i * .05)));
    const cai = sai(rl(s, .98, 1.30)), bola = 60 * r(s, .98, 1.12), centro = [(w / 2 - ox) / z, mix(-h * .7, h * .46 - oy, cai) / z];
    const meta = [], op = [];
    for (let i = 0; i < 4; i++) {
      const a = r(s, 1.36 + i * .06, 1.80 + i * .06), b = r(s, 1.56 + i * .06, 1.98 + i * .06), g = cam.foc; let [x, y] = c[i];
      for (let k = 0; k < 4; k++) if (k !== i && g[k] > 0) { const f = g[k] * (q ? 3.2 : 2.1); x += (c[i][0] - c[k][0]) * f; y += (c[i][1] - c[k][1]) * f; }
      if (a < 1) { x = mix(centro[0], x, a); y = mix(centro[1], y, a) - Math.sin(Math.PI * a) * 26; }
      let t = i === 0 ? [0, 1].map(k => TR[0][k] * rp[0] + TR[1][k] * rp[1] + TR[2][k] * rp[2]) : i === 3 ? [0, 1].map(k => TP[0][k] * pr[0] + TP[1][k] * pr[1] + TP[2][k] * pr[2]) : i === 1 ? [190, 94] : [190, 84];
      let caixaT = t; if (i === 0 && rp[0] > 0) { const d = TR[1]; caixaT = [mix(t[0], d[0], rp[0]), mix(t[1], d[1], rp[0])]; }
      if (i === 3 && !q) y += (t[1] - 88) * (1 - cam.quanto); // no computador, o player cresce para baixo
      const pres = some[i];
      const flut = Math.sin(T * .9 + i * 1.7) * 1.6 * (1 - cam.quanto * .3), X = ox + x * z + puxa[i].x.x, Y = oy + (y + flut) * z + puxa[i].y.x;
      const kx = mix(bola, caixaT[0], b) * z * mix(.3, 1, pres), ky = mix(bola, caixaT[1], b) * z * mix(.3, 1, pres), redondo = Math.min(kx, ky), disco = i === 0 ? rp[2] : 0;
      const raio = v => mix(Math.min(v * 84 / 100 * z, redondo), redondo, Math.max(1 - b, disco, 1 - lim(pres * 1.3 - .3)));
      W.set([X, Y, kx, ky], i * 4); K.set([raio(est[0]), raio(11), s < .985 || pres < .03 ? 0 : 1, mix(2.45, 2, Math.max(1 - b, disco))], i * 4);
      meta.push([X, Y, z * mix(.3, 1, pres)]); op.push(r(s, 1.84 + i * .06, 2.08 + i * .06) * lim(pres * 2 - 1));
      if (antes[i] !== undefined && s > 2 && (antes[i] > .5) !== (pres > .5)) jorro(X, Y, 4, q ? .7 : 1); antes[i] = pres;
    }
    ultimoW = meta; const enc2 = 1 - .15 * lim((est[0] - 45) / 55);

    // painel, cursor e a onda que troca o tema
    const abre = r(s, 7.28, 7.62) * (1 - r(s, 10.12, 10.42)), P = o.pan, onde = ([x, y, l, a], f) => [P.x + x + l * f, P.y + y + a / 2];
    painel.style.visibility = abre < .01 ? 'hidden' : 'visible'; if (abre >= .01) { painel.style.opacity = lim(abre * 2.2); painel.style.scale = mix(.35, 1, abre); est.forEach((e, i) => { const l = linhas[i]; const val = s > 9.42 ? [11, 100, 0, 0, 0][i] : Math.round(e); if (l.v !== val) { l.v = val; l.b.style.setProperty('--v', val / 100); l.o.textContent = val; } }); }
    const virou = s > 9.42; if (sel.classList.contains('b') !== virou) { sel.classList.toggle('b', virou); }
    const alvoVista = onde(P.vista, .5), maior = Math.hypot(Math.max(alvoVista[0], w - alvoVista[0]), Math.max(alvoVista[1], h - alvoVista[1])) + 130, onda = s <= 9.42 ? 0 : maior * Math.pow(rl(s, 9.42, 10.0), 1.5) + 1;
    {
      const cal = [W[4] + W[6] * .55, W[5] - W[7] * .3], fora = [w * .74, h * 1.08], th = i => onde(P.barras[i], est[i] / 100); let c0;
      const pts = [[2.2, fora], [2.55, cal, 1], [3.14, cal, 1], [3.45, [w * .55, h * 1.1]], [6.85, fora], [7.18, o.tray], [7.34, o.tray], [7.70, th(0)], [8.32, th(0), 1], [8.42, th(2), 1], [8.70, th(2), 1], [8.80, th(3), 1], [9.10, th(3), 1], [9.32, alvoVista], [9.52, alvoVista], [9.95, [w * .6, h * 1.1]]];
      let i = 0; while (i < pts.length - 2 && s > pts[i + 1][0]) i++; const [a, pa] = pts[i], [b, pb] = pts[i + 1], t = r(s, a, b); c0 = [mix(pa[0], pb[0], t), mix(pa[1], pb[1], t)]; const vis = (s > 2.2 && s < 3.45) || (s > 6.85 && s < 9.95), aperta = (s > 2.56 && s < 3.06) || (s > 7.20 && s < 7.27) || (s > 7.72 && s < 8.31) || (s > 8.43 && s < 8.69) || (s > 8.81 && s < 9.09) || (s > 9.36 && s < 9.44);
      cursor.style.visibility = vis ? 'visible' : 'hidden'; cursor.style.translate = `${c0[0]}px ${c0[1]}px`; cursor.style.scale = aperta ? .84 : 1;
    }

    // vidro
    A.set([est[1] / 100, est[2] / 100, est[3] / 100, est[4] / 100, 1, 1]);
    if (naGota && !pega && (espera -= dt) < 0 && s < .1) { espera = 1.4 + Math.random() * 1.8; solta(gX + (Math.random() - .5) * tam * .5, gY + tam * .35, 0, 0, 5 + Math.random() * 13); }
    B.fill(0); bolhas = bolhas.filter(b => { b.idade += dt; b.vy += (-(30 + b.alvo * 3.2) - b.vy) * (1 - Math.exp(-dt * 2.2)); b.vx += (Math.sin(b.idade * 2.3 + b.f) * 14 - b.vx) * (1 - Math.exp(-dt * 1.9)); b.x += b.vx * dt; b.y += b.vy * dt; const m = b.idade > b.vida; b.r += ((m ? 0 : b.alvo) - b.r) * (1 - Math.exp(-dt * (m ? 22 : 6))); return b.idade < b.vida + .25 && b.y > -40; }); bolhas.forEach((b, i) => B.set([b.x, b.y, b.r], i * 3));
    gl.uniform2f(u.R, w, h); gl.uniform1f(u.E, o.esc); gl.uniform1f(u.T, T); gl.uniform4f(u.P, fx, fy, zp, z); const desce = 1 + 1.6 * r(s, .05, .8);
    gl.uniform4f(u.H, naGota ? .90 : .40, .90 + (.40 - .90) * porta, h * .36 * desce, h * (naGota ? .535 : 9) * desce); gl.uniform4f(u.G, gX, gY, naGota ? G : 0, porta); gl.uniform2f(u.Z, mix(ex.x, 1, sobe), mix(ey.x, 1, sobe)); gl.uniform4fv(u.W, W); gl.uniform4fv(u.K, K);
    gl.uniform3f(u.D, rp[0] * r(s, 1.86, 2.14), 12 * z, uniao * z); gl.uniform3f(u.V, alvoVista[0], alvoVista[1], onda); gl.uniform3fv(u.B, B); gl.uniform1fv(u.A, A); gl.drawArrays(gl.TRIANGLES, 0, 3);

    // conteúdo por cima do vidro
    const d = new Date(), seg = d.getSeconds() + d.getMilliseconds() / 1000, cheio = onda >= maior; camadas[0].style.display = cheio ? 'none' : ''; camadas[1].style.display = onda ? '' : 'none'; if (onda) camadas[1].style.clipPath = cheio ? 'none' : `circle(${onda}px at ${alvoVista[0]}px ${alvoVista[1]}px)`;
    for (const c of pecas) { const m = meta[c.w], pe = (c.w === 0 ? rp : c.w === 3 ? pr : [1])[c.e] ?? 1, a = op[c.w] * lim(pe * 2 - 1); if (a < .01 || (c.t ? !onda : cheio)) { if (c.op !== 0) { c.s.style.visibility = 'hidden'; c.op = 0; } continue; }
      if (c.op === 0 || c.op === -1) c.s.style.visibility = 'visible'; if (c.op !== a) { c.s.style.opacity = a; c.op = a; } const k = m[2] / 2 * (c.t || c.w === 0 && c.e !== 1 ? 1 : enc2) * mix(.94, 1, a); c.s.style.transform = `translate(${m[0] - c.l}px,${m[1] - c.a}px) scale(${k})`;
      if (c.pont.length) { const g = [((d.getHours() % 12) + d.getMinutes() / 60) * 30, (d.getMinutes() + seg / 60) * 6, Math.floor(seg) * 6 + 6 * sai(lim((seg % 1) * 6)) - 6]; c.pont.forEach((l, i) => l.setAttribute('transform', `rotate(${g[i]} 112 112)`)); } }
    // texto da página
    const sumiu = r(s, .02, .36); chamada.style.opacity = 1 - sumiu; chamada.style.translate = `0 ${-sumiu * h * .16}px`; chamada.style.visibility = sumiu > .99 ? 'hidden' : 'visible'; dica.style.opacity = 1 - lim(s * 9);
    for (const l of legendas) { const [a, b] = l.faixa ??= l.dataset.de.split(' ').map(Number), en = r(s, a, a + .22), sa = b > 90 ? 0 : r(s, b - .2, b), op = en * (1 - sa); l.style.visibility = op < .01 ? 'hidden' : 'visible'; l.style.opacity = op; l.style.translate = `0 ${(1 - en) * 34 - sa * 34}px`; l.style.filter = op < .99 ? `blur(${(1 - op) * 8}px)` : ''; }
    const marca = (ls, i) => ls.forEach((l, k) => l.classList.toggle('sim', k === i)); marca(lR, rp.indexOf(Math.max(...rp))); marca(lP, pr.indexOf(Math.max(...pr)));
    barraWin.style.translate = `0 ${(1 - r(s, 1.3, 1.6)) * 60}px`; barraWin.classList.toggle('aceso', s > 7.1 && s < 10.1);
    // a mesa inteira vira uma tela e recua
    const f = r(s, 11.35, 12.05); quadroTela.style.transform = f > 0 ? `translateY(${-f * h * (q ? .10 : .075)}px) scale(${mix(1, q ? .74 : .64, f)}) rotateX(${f * 17}deg) rotateY(${f * (px * 5 - (q ? 0 : 7))}deg)` : ''; quadroTela.style.borderRadius = f > 0 ? `${f * 34}px` : ''; raiz.classList.toggle('longe', f > .5);
  }

  // ---------- entrada ----------
  const rola = () => { const c = raiz.getBoundingClientRect(); alvo = lim(-c.top / (o.h * VH), 0, FIM); }; addEventListener('scroll', rola, { passive: true }); addEventListener('resize', rola); rola(); s = alvo;
  addEventListener('pointermove', e => { if (e.pointerType !== 'touch') { mx = e.clientX / o.w * 2 - 1; my = e.clientY / o.h * 2 - 1; } }, { passive: true });
  const fixo = $('.fixo'), acha = (x, y) => { if (s < .06) return Math.hypot(x - casaX - gx.x, y - casaY - gy.x - tam * .1) < tam * .62 ? -1 : null; if (s < 2.05 || s > 11.3) return null; for (let i = 0; i < 4; i++) if (K[i * 4 + 2] && Math.abs(x - W[i * 4]) < W[i * 4 + 2] && Math.abs(y - W[i * 4 + 1]) < W[i * 4 + 3]) return i; return null; };
  fixo.addEventListener('pointerdown', e => { if (e.target.closest('a,button') || s > 11.3) return; const c = fixo.getBoundingClientRect(), x = e.clientX - c.left, y = e.clientY - c.top, i = acha(x, y); if (i === null || (e.pointerType === 'touch' && i >= 0)) { if (s < .06 || s > 2) jorro(x, y, 3); return; } pega = { i, x, y, t: e.timeStamp, andou: 0 }; fixo.setPointerCapture(e.pointerId); fixo.style.cursor = 'grabbing'; });
  fixo.addEventListener('pointermove', e => { const c = fixo.getBoundingClientRect(), x = e.clientX - c.left, y = e.clientY - c.top; if (!pega) { if (e.pointerType !== 'touch') fixo.style.cursor = acha(x, y) !== null ? 'grab' : ''; return; }
    const dx = x - pega.x, dy = y - pega.y, dt = Math.max((e.timeStamp - pega.t) / 1000, .004), [mX, mY] = pega.i < 0 ? [gx, gy] : [puxa[pega.i].x, puxa[pega.i].y]; Object.assign(pega, { x, y, t: e.timeStamp }); mX.v += (dx / dt - mX.v) * .35; mY.v += (dy / dt - mY.v) * .35; mX.x += dx; mY.x += dy; pega.andou += Math.hypot(dx, dy); });
  const larga = () => { if (!pega) return; if (pega.andou < 5) jorro(pega.x, pega.y, 5); pega = null; fixo.style.cursor = ''; }; fixo.addEventListener('pointerup', larga); fixo.addEventListener('pointercancel', larga);

  // só desenha enquanto aparece; se o aparelho não acompanhar, baixa a resolução
  let vendo = false, id = 0, ant = 0, lentos = 0;
  const roda = t => { if (ant && t - ant > 28 && t - ant < 200) { if (++lentos > 14 && o.max > .55) { o.max = Math.max(.55, o.max * .8); o.mede(); lentos = 0; } } else if (lentos) lentos -= .5; ant = t; for (let i = 0; i < 4; i++) if (!pega || pega.i !== i) { passo(puxa[i].x, 0, .5, .6, .016); passo(puxa[i].y, 0, .5, .6, .016); } quadro(t); id = vendo ? requestAnimationFrame(roda) : 0; };
  new IntersectionObserver(e => { vendo = e.at(-1).isIntersecting; if (vendo && !id) { ant = 0; id = requestAnimationFrame(roda); } }).observe(raiz);
  Object.assign(raiz, { gota: { ir: q => { alvo = s = q; v = 0; }, quadro, get s() { return s; }, o } });
  return true;
}

const raiz = document.getElementById('topo');
try {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) throw 0;
  document.documentElement.classList.add('viaja'); raiz.style.setProperty('--cenas', FIM * VH + 1);
  if (!monta(raiz)) throw 0;
  for (const [n, s] of Object.entries(MARCAS)) { const a = document.createElement('i'); a.id = 'cena-' + n; a.className = 'marca-cena'; a.style.top = `calc(100svh * ${s * VH})`; raiz.append(a); document.querySelectorAll(`nav a[href="#${n}"]`).forEach(l => l.href = '#cena-' + n); }
} catch (e) { if (e) console.error(e); document.documentElement.classList.remove('viaja'); }
})();
