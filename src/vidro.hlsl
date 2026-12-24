// Gota — vidro dos widgets.
// Tema 0: Liquid Glass (refração por Snell + dispersão espectral nas bordas).
// Tema 1: Windows Vista (Aero: desfoque, reflexo na metade de cima, aurora).
// Windows 98: placa cinza; relevo, título e o resto vêm prontos no conteúdo. Entra e sai por trama de pontos.

#define MAX_W 6
#define MAX_B 48

cbuffer Cena : register(b0) {
    float4 tela;            // largura, altura, tempo, tema (0..1)
    float4 geral;           // nº widgets, nº bolhas, união entre widgets, união com bolhas
    float4 luz;             // direção x,y; escala; fosco
    float4 extra;           // amostras do espectro (cai em GPU fraca); refração; prisma; opacidade
    float4 forma;           // relógio: disco, placa; luz na borda; sombra
    float4 retro;           // Windows 98: quanto já entrou (0..1), tamanho do ponto, entrando (1) ou saindo (0), na troca
    float4 A[8];            // anéis do Claude e do Codex, quatro linhas cada: [0] centro (-1..1) e meio tamanho  [1] cheio, girando, chamando, raio  [2] meia espessura, widget (-1 = nenhum), giro no 98, anel de dentro (-1 = nenhum)  [3] âmbar: fora, dentro
    float4 W[MAX_W * 4];    // [0] cx,cy,hx,hy  [1] raio,tipo,mistura,opacidade  [2] atlas uv  [3] foco,raio da placa do relógio,bisel,clarear
    float4 B[MAX_B];        // x,y,raio,brilho
};

Texture2D fundo : register(t0);
Texture2D meio  : register(t1);
Texture2D forte : register(t2);
Texture2D contA : register(t3);
Texture2D contB : register(t4);
Texture2D<float> sdfA : register(t5);
Texture2D<float> sdfB : register(t6);
SamplerState linha : register(s0);

float4 vs(uint i : SV_VertexID) : SV_Position {
    return float4(i == 2 ? 3 : -1, i == 1 ? -3 : 1, 0, 1);
}

// ---------- desfoque (dual kawase) ----------
float4 desce(float4 sp : SV_Position) : SV_Target {
    float w, h; fundo.GetDimensions(w, h);
    float2 t = 1 / float2(w, h), uv = sp.xy * 2 * t;
    float3 c = fundo.SampleLevel(linha, uv, 0).rgb * 4;
    c += fundo.SampleLevel(linha, uv + t * float2(-1, -1), 0).rgb + fundo.SampleLevel(linha, uv + t * float2(1, -1), 0).rgb;
    c += fundo.SampleLevel(linha, uv + t * float2(-1, 1), 0).rgb + fundo.SampleLevel(linha, uv + t * float2(1, 1), 0).rgb;
    return float4(c / 8, 1);
}
float4 sobe(float4 sp : SV_Position) : SV_Target {
    float w, h; fundo.GetDimensions(w, h);
    float2 t = .5 / float2(w, h), uv = sp.xy * t;
    float3 c = 0;
    c += fundo.SampleLevel(linha, uv + t * float2(-2, 0), 0).rgb + fundo.SampleLevel(linha, uv + t * float2(2, 0), 0).rgb;
    c += fundo.SampleLevel(linha, uv + t * float2(0, -2), 0).rgb + fundo.SampleLevel(linha, uv + t * float2(0, 2), 0).rgb;
    c += (fundo.SampleLevel(linha, uv + t * float2(-1, 1), 0).rgb + fundo.SampleLevel(linha, uv + t * float2(1, 1), 0).rgb) * 2;
    c += (fundo.SampleLevel(linha, uv + t * float2(-1, -1), 0).rgb + fundo.SampleLevel(linha, uv + t * float2(1, -1), 0).rgb) * 2;
    return float4(c / 12, 1);
}

// ---------- campo de distância ----------
struct S { float d; float2 g; float b; };   // distância, normal para fora, largura do bisel

S caixa(float2 p, float2 h, float r, float b) {
    S s; s.b = b;
    float2 q = abs(p) - h + r, sg = float2(p.x < 0 ? -1 : 1, p.y < 0 ? -1 : 1);
    if (q.x > 0 && q.y > 0) {               // canto contínuo (superelipse), não um arco de círculo
        const float n = 2.45;
        float2 e = pow(q, n - 1);
        s.d = pow(e.x * q.x + e.y * q.y, 1 / n) - r;
        s.g = normalize(e) * sg;
    } else {
        s.d = max(q.x, q.y) - r;
        s.g = q.x > q.y ? float2(sg.x, 0) : float2(0, sg.y);
    }
    return s;
}
float lerSdf(float2 uv, float m) {
    return lerp(sdfA.SampleLevel(linha, uv, 0), sdfB.SampleLevel(linha, uv, 0), m) * 64;
}
S digitos(float2 p, float2 h, float m, float b) {
    S s; s.b = b;
    float2 dentro = clamp(p, -h + 1, h - 1), uv = dentro / h * .5 + .5, e = 1.25 / (2 * h);
    float2 g = float2(lerSdf(uv + float2(e.x, 0), m) - lerSdf(uv - float2(e.x, 0), m),
                      lerSdf(uv + float2(0, e.y), m) - lerSdf(uv - float2(0, e.y), m));
    float2 fora = p - dentro;
    s.d = lerSdf(uv, m) + length(fora);
    s.g = normalize(g + fora + float2(1e-5, 1e-5));
    return s;
}
S une(S a, S b, float k) {                  // união suave; a normal misturada por h é a derivada exata
    if (k < .01) { if (a.d < b.d) return a; return b; }
    float h = saturate(.5 + .5 * (b.d - a.d) / k);
    S r;
    r.d = lerp(b.d, a.d, h) - k * h * (1 - h);
    r.g = normalize(lerp(b.g, a.g, h) + float2(1e-5, 0));
    r.b = lerp(b.b, a.b, h);
    return r;
}

S entre(S a, S b, float t) {
    // sem retornos antecipados: eles fazem o fxc estourar a pilha
    S r; r.d = lerp(a.d, b.d, t); r.g = normalize(lerp(a.g, b.g, t) + 1e-5); r.b = lerp(a.b, b.b, t); return r;
}

struct Campo { S s; int dono; float dw; S bolha; float brilho; };

Campo campo(float2 p) {
    Campo c;
    c.s.d = 1e5; c.s.g = float2(0, 1); c.s.b = 20; c.dono = -1; c.dw = 1e5;
    c.bolha.d = 1e5; c.bolha.g = float2(0, 1); c.bolha.b = 1; c.brilho = 1;
    [loop] for (int i = 0; i < (int)geral.x; i++) {
        float4 a = W[i * 4], b = W[i * 4 + 1], e = W[i * 4 + 3];
        if (b.w < .01) continue;
        S s;
        if (b.y > .5) {                     // relógio: dígitos de vidro, disco ou placa, e tudo entre eles
            float2 q = p - a.xy; float l = max(length(q), 1e-4);
            S disco; disco.d = l - b.x; disco.g = q / l; disco.b = 22 * luz.z; s = disco;
            [branch] if (forma.x < .999 && forma.y < .999) s = entre(digitos(q, a.zw, b.z, e.z), disco, forma.x);
            s = entre(s, caixa(q, a.zw, e.y, 30 * luz.z), forma.y);
        } else s = caixa(p - a.xy, a.zw, b.x, e.z);
        s.d += (1 - b.w) * 40;
        if (s.d < c.dw) { c.dw = s.d; c.dono = i; }
        c.s = une(c.s, s, geral.z);
    }
    S lisa = c.s;
    [loop] for (int j = 0; j < (int)geral.y; j++) {
        float4 b = B[j]; float2 q = p - b.xy; float l = max(length(q), 1e-4);
        S s; s.d = l - b.z; s.g = q / l; s.b = max(b.z, 1);
        if (s.d < c.bolha.d) { c.bolha = s; c.brilho = b.w; }
        c.s = une(c.s, s, min(geral.w, b.z * 1.6));
    }
    return c;
}

// ---------- óptica ----------
float3 borrado(float2 px, float f) {
    float2 uv = px / tela.xy;
    float3 a = fundo.SampleLevel(linha, uv, 0).rgb, m = meio.SampleLevel(linha, uv, 0).rgb, z = forte.SampleLevel(linha, uv, 0).rgb;
    return f < .5 ? lerp(a, m, f * 2) : lerp(m, z, f * 2 - 1);
}
float3 espectro(float w) {                  // 0 = vermelho, 1 = violeta
    float3 c = (w - float3(.14, .47, .80)) / float3(.21, .20, .21);
    float3 e = exp(-c * c);
    e.r += .28 * exp(-pow((w - 1) / .12, 2));
    return e;
}
float3 matiz(float a) { return .5 + .5 * cos(6.2832 * (a + float3(0, .33, .67))); }
float ruido(float2 p) { return frac(52.9829189 * frac(dot(p, float2(.06711056, .00583715)))); }
float lum(float3 c) { return dot(c, float3(.299, .587, .114)); }

// Quanto a luz anda de lado ao cruzar um bisel em esquadro-círculo (Snell).
float desvio(float sinI, float n, float prof) { return tan(asin(sinI) - asin(sinI / n)) * prof; }

float3 refrata(float2 p, S s, float f, float forca, out float x) {
    float t = max(-s.d, 0); x = saturate(t / s.b);
    float inv = 1 - x, i4 = inv * inv * inv * inv;
    if (inv < .004 || forca < .01) return borrado(p, f);
    float h = pow(max(1 - i4, 1e-4), .25);
    float incl = inv * inv * inv / max(h * h * h, .05);
    float sinI = incl / sqrt(1 + incl * incl);
    float prof = s.b * (.70 + .85 * h) * forca;
    float canto = 2 * abs(s.g.x * s.g.y);   // 0 nas laterais retas, 1 na diagonal do canto
    float disp = (.20 + .46 * canto) * extra.z;
    float3 soma = 0, peso = 0; float jit = ruido(p), fb = max(f * (.35 + .65 * x), min(.30, s.b * .012));
    const int N = extra.z < .01 ? 1 : (int)extra.x;   // sem prisma, uma amostra basta
    [loop] for (int i = 0; i < N; i++) {
        float w = (i + jit) / N;
        float d = desvio(sinI, 1.38 + disp * (w - .35), prof);
        float3 e = espectro(w);
        soma += borrado(p - s.g * d, fb) * e; peso += e;
    }
    return soma / peso;
}

// prisma: a luz branca que entra pelo canto sai aberta em arco-íris, do vermelho (fora) ao violeta (dentro)
float3 prisma(S s, float t, float a1, float a2, float lf) {
    float quina = pow(2 * abs(s.g.x * s.g.y), 1.4), faixa = (t - .8 * luz.z) / (s.b * lerp(.22, .40, quina));
    float3 arco = lerp(espectro(saturate(faixa)), 1, .10) * smoothstep(0, .12, faixa) * pow(saturate(1.12 - faixa), .8);
    return arco * (.08 + 1.05 * quina * (.35 + .65 * a1 + .75 * a2)) * (.62 + .38 * lf) * extra.z;
}

// 0 = corpo do widget, 1 = bolha; contínuo, para o pescoço entre os dois não ter emenda
float bolhice(Campo c) { return smoothstep(-5 * luz.z, 5 * luz.z, c.dw - max(c.bolha.d, -4 * luz.z)); }

float3 liquid(float2 p, Campo c, float clarear, float foco, float2 L) {
    S s = c.s; float t = max(-s.d, 0), e = luz.z, mb = bolhice(c);
    float f = lerp(lerp(luz.w, luz.w * .5, clarear), .06, mb);
    float2 q = p; float anel = 0, ponto = 0;
    if (c.bolha.d < 0 && c.dw < 0) {        // bolha de ar dentro do vidro: lente que diverge
        float tb = -c.bolha.d, xb = saturate(tb / c.bolha.b), dentro = saturate(-c.dw / (8 * e)) * (1 - mb);
        q += c.bolha.g * pow(1 - xb, 2) * c.bolha.b * .9 * dentro;
        anel = exp(-tb / (1.3 * e)) * (.25 + .75 * pow(saturate(-dot(c.bolha.g, L)), 2)) * dentro;
        ponto = smoothstep(.30, .12, length(c.bolha.g * (1 - xb) - L * .55)) * dentro;
    }
    float x; float3 col = refrata(q, s, f, extra.y, x);
    float g = lum(col); col = max(lerp(g.xxx, col, 1.28), 0);

    // escurece mais quando o fundo é claro, pra manter o texto legível
    float lf = lum(forte.SampleLevel(linha, p / tela.xy, 0).rgb);
    float esc = lerp(.16, .46, smoothstep(.25, .85, lf)) * (1 - clarear);
    col = lerp(col, float3(.07, .07, .09), esc * lerp(.40, 1, x) * (1 - mb));
    col = lerp(col, 1, clarear * lerp(.06, .26, x) * (1 - mb));
    col = lerp(col, lerp(float3(.105, .105, .115), .95, clarear), extra.w * (1 - mb));
    col += foco * .045 * (1 - mb);

    // luz na borda: forte de um lado, eco do outro, com iridescência nos cantos
    float a1 = pow(saturate(dot(s.g, L)), 2.2), a2 = pow(saturate(-dot(s.g, L)), 2.6);
    float canto = 2 * abs(s.g.x * s.g.y);
    float3 iris = lerp(1, matiz(atan2(s.g.y, s.g.x) * .75 + t / (7 * e)) * 1.5, (.22 + .38 * canto) * extra.z);
    float fio = exp(-pow(t / (1.25 * e), 2)), halo = exp(-t / (s.b * .30));
    float brilho = lerp(forma.z, 1, mb);
    col += brilho * iris * fio * (.20 + .95 * a1 + .70 * a2);
    col += brilho * iris * halo * (.05 + .16 * a1 + .20 * a2);
    col += prisma(s, t, a1, a2, lf) * lerp(1, .5, mb);
    col += anel * .55 + ponto * .7;
    if (mb > 0) {
        float2 n = s.g * (1 - x);
        col += (smoothstep(.34, .10, length(n - L * .58)) * .85 + smoothstep(.30, .0, length(n + L * .66)) * .22) * mb;
        col += matiz(x * 1.3 + dot(n, L)) * pow(1 - x, 3) * .22 * mb;
    }
    return col;
}

float3 vistaBolha(float2 p, S s) {          // bolha brilhante estilo Frutiger Aero
    float e = luz.z, t = max(-s.d, 0), x = saturate(t / s.b); float2 n = s.g * (1 - x);
    float3 col = borrado(p + n * s.b * .5, .1);
    col = lerp(col, float3(.45, .85, 1), .10 + .45 * pow(1 - x, 2.5));
    col += matiz(dot(n, float2(.8, .5)) + tela.z * .08) * pow(1 - x, 2) * .22;
    col = lerp(col, 1, smoothstep(.62, .18, length((n - float2(-.05, -.48)) * float2(.8, 1.5))) * .75);
    return col + exp(-t / (1.1 * e)) * .5 + smoothstep(.55, .0, length(n - float2(.15, .6))) * float3(.25, .5, .45);
}

float3 vista(float2 p, Campo c, float2 L) {
    S s = c.s; float t = max(-s.d, 0), e = luz.z, mb = bolhice(c);
    if (mb > .999) return vistaBolha(p, s);
    float4 a = W[max(c.dono, 0) * 4], w1 = W[max(c.dono, 0) * 4 + 1];
    float2 meia = w1.y > .5 ? lerp(a.zw, w1.xx, forma.x) : a.zw; float clarear = W[max(c.dono, 0) * 4 + 3].w;
    float2 u = clamp((p - a.xy) / meia, -1.15, 1.15);   // -1..1
    float x; float3 col = extra.y < .01 ? borrado(p - s.g * pow(saturate(1 - t / (7 * e)), 2) * 6 * e, luz.w) : refrata(p, s, luz.w, extra.y, x);
    col = lerp(lum(col).xxx, col, 1.35);
    col = lerp(col, float3(.05, .15, .23), .46);
    col = lerp(col, float3(.045, .12, .17), extra.w);
    col = lerp(col, 1, clarear * .42);
    // aurora (mais contida sobre fundo claro)
    float ca = 1 - .55 * smoothstep(.15, .6, lum(col));
    float v = u.y * .5 + .5, T = tela.z * .35;
    float o1 = .62 + .10 * sin(u.x * 2.1 + T) + .05 * sin(u.x * 4.7 - T * 1.7);
    float o2 = .78 + .08 * sin(u.x * 1.6 - T * .8 + 2) + .05 * sin(u.x * 5.3 + T * 1.3);
    col += float3(.05, .55, .50) * exp(-pow((v - o1) / .13, 2)) * .36 * ca;
    col += float3(.30, .75, .25) * exp(-pow((v - o2) / .10, 2)) * .28 * ca;
    col += float3(.10, .45, .85) * pow(saturate(v), 4) * .38 * ca;
    // faixas diagonais do Aero
    float dg = u.x * .9 - u.y * .45;
    float lig = forma.z;
    col += lig * (smoothstep(.10, .16, dg) - smoothstep(.34, .42, dg)) * .055 + lig * (smoothstep(.50, .53, dg) - smoothstep(.60, .66, dg)) * .045;
    // reflexo: corte nítido e curvo na metade de cima
    float corte = -.06 - .13 * u.x * u.x;
    float br = 1 - smoothstep(corte - .012, corte + .012, u.y);
    col = lerp(col, 1, lig * br * lerp(.10, .36, saturate((corte - u.y) / (1 + corte))));
    // moldura: fio escuro fora, fio claro dentro
    col = lerp(col, float3(.02, .05, .08), .62 * (1 - smoothstep(.5 * e, 1.9 * e, t)));
    float cl = smoothstep(.7 * e, 2 * e, t) * (1 - smoothstep(2 * e, 3.4 * e, t));
    col = lerp(col, 1, lig * cl * lerp(.62, .30, saturate(v)));
    col += lig * float3(.5, .85, 1) * exp(-t / (6 * e)) * .10;
    if (extra.z > .01) { float l = dot(s.g, L); col += prisma(s, t, pow(saturate(l), 2.2), pow(saturate(-l), 2.6), lum(col)); }
    if (mb > 0) col = lerp(col, vistaBolha(p, s), mb);
    return col;
}

static const float PONTOS[16] = { 0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5 };
float trama(float2 p) { uint2 q = (uint2)(p / retro.y) % 4; return (PONTOS[q.y * 4 + q.x] + .5) / 16; }

// ---------- anéis dos limites de IA ----------
static const float V = 6.2831853;
// Um arco no estilo dos anéis de Atividade: trilho no tom da cor, pontas redondas, claro na ponta e com sombra na frente dela.
float4 arco(float2 u, float r, float a, float f, float R, float H, float3 cor, float px) {
    float faixa = saturate(.5 - (abs(r - R) - H) / px); float4 o = float4(lerp(cor, 1, .35), 1) * .23 * faixa;
    if (f <= .004) return o;
    float2 ini = float2(0, -R), fim = float2(sin(f * V), -cos(f * V)) * R; float di = length(u - ini), df = length(u - fim), d = (a <= f ? abs(r - R) : min(di, df)) - H;
    float3 k = lerp(cor * .80, lerp(cor, 1, .10), a <= f ? smoothstep(0, 1, a / f) : di < df ? 0 : 1);
    o = lerp(o, float4(k, 1), saturate(.5 - d / px));
    float s = a > f || f > .92 ? exp(-max(df - H, 0) / (H * .55)) * faixa * .38 * (a > f || a < .25) : 0; if (df < H) s = 0;
    return o * (1 - s) + float4(0, 0, 0, s);
}
// `q` é o ponto no widget (-1..1) e `px` o tamanho de um pixel nas unidades dele. Devolve cor pré-multiplicada.
float4 anelIa(float4 a0, float4 a1, float4 a2, float4 a3, float2 q, float px, float tema) {
    float2 u = (q - a0.xy) * a0.zw; float R = a1.w, H = a2.x, r = length(u);
    if (r > R + H + 14) return 0;
    float a = frac(atan2(u.x, -u.y) / V + 1), d = abs(r - R) - H; const float3 ambar = float3(1, .70, .25);
    float3 verde = lerp(float3(.19, .82, .35), float3(.61, .91, .29), tema), cor = lerp(verde, ambar, a3.x), claro = lerp(cor, 1, .45);
    float cob = saturate(.5 - d / px), pulso = a1.z * (.5 + .5 * sin(tela.z * 3.4));
    float4 o = arco(u, r, a, a1.x, R, H, cor, px); o = lerp(o, float4(cor, 1), cob * .75 * pulso);
    // cometa: cabeça redonda e cauda que some atrás dela
    float g = frac(tela.z * .52), atras = frac(g - a); float2 c = float2(sin(g * V), -cos(g * V)) * R; float dc = length(u - c);
    float cauda = pow(saturate(1 - atras / .42), 1.8) * cob, ponta = saturate(.5 - (dc - H) / px);
    o = lerp(o, float4(lerp(cor, claro, max(pow(cauda, 4), ponta)), 1), max(cauda * .95, ponta) * a1.y);
    if (a2.w >= 0) { float4 n = arco(u, r, a, a2.w, R - H * 2.4, H, lerp(lerp(verde, 1, .55), float3(1, .82, .54), a3.y), px); o = o * (1 - n.a) + n; }        // por dentro, a outra janela
    float luzinha = (exp(-max(dc - H, 0) / 4.5) * .42 * a1.y + exp(-max(d, 0) / 4.5) * .34 * pulso) * (1 - o.a);
    return o + float4(cor, 1) * luzinha;
}
// No 98: dezesseis luzes duras, em pontos do tamanho dos da tela; trabalhando, três delas correm.
float4 anel98(float4 a0, float4 a1, float4 a2, float4 a3, float2 q) {
    float2 u = (q - a0.xy) * a0.zw; float r = length(u); bool fora = abs(r - a1.w) <= a2.x, dentro = a2.w >= 0 && abs(r - (a1.w - a2.x - 4)) <= 1.6; if (!fora && !dentro) return 0;
    float a = frac(atan2(u.x, -u.y) / V + 1) * 16, i = floor(a); if (dentro) { float3 c = a3.y > .5 ? float3(1, .62, 0) : float3(0, .62, 0); return float4(a < a2.w * 16 ? c : c * .26, 1); } if (abs(frac(a) - .5) * r * .3927 > r * .19635 - 1.5) return 0;
    float atras = (a2.z - i + 32) % 16; bool corre = a1.y > .5 && atras < 3, pisca = a1.z > .5 && a2.z % 8 < 4; float3 c = a3.x > .5 ? float3(1, .70, 0) : float3(0, .88, 0);
    return float4(corre ? lerp(c, 1, .62) : pisca || i < round(a1.x * 16) ? c : c * .25, 1);
}

float4 ps(float4 sp : SV_Position) : SV_Target {
    float2 p = sp.xy; float e = luz.z, tema = tela.w;
    Campo c = campo(p);
    float cob = saturate(.5 - c.s.d);
    int k = max(c.dono, 0); float4 w3 = W[k * 4 + 3], w1 = W[k * 4 + 1];
    float2 L = normalize(luz.xy); bool velho = retro.x > .001 && trama(p) < retro.x;     // este ponto já é do Windows 98?

    // sombra: difusa e deslocada; bolhas pequenas quase não projetam
    float sombra = 0;
    [branch] if (velho) sombra = cob < 1 && campo(p - round(float2(4, 5) * e)).s.d < 0 ? .30 * forma.w : 0;   // chapada, sem desfoque
    else [branch] if (cob < 1 && forma.w > .01) {
        Campo z = campo(p - float2(0, lerp(9, 4, tema) * e));
        float dd = max(z.s.d, 0) / e, peso = saturate(z.s.b / (18 * e));
        sombra = lerp(.26 * exp(-dd / 11) + .10 * exp(-dd / 3), .52 * exp(-dd * dd / 60), tema) * lerp(.35, 1, peso) * forma.w;
    }
    float4 r = float4(0, 0, 0, sombra); float3 col = 0;
    if (cob > 0) {
        [branch] if (velho) col = lerp(borrado(p, luz.w), 192. / 255, .35 + .65 * extra.w);
        else {
            if (tema < .999) col += liquid(p, c, w3.w, w3.x, L) * (1 - tema);
            if (tema > .001) col += vista(p, c, L) * tema;
            col += (ruido(p + 17) - .5) / 255;
        }
        r = float4(saturate(col) * cob, cob + sombra * (1 - cob));
    }

    // conteúdo (texto, anéis, capa do álbum) por cima do vidro
    [loop] for (int i = 0; i < (int)geral.x; i++) {
        float4 a = W[i * 4], b = W[i * 4 + 1], uv = W[i * 4 + 2];
        float2 q = (p - a.xy) / a.zw;
        if (b.w < .01 || max(abs(q.x), abs(q.y)) >= 1) continue;
        float2 t = uv.xy + (q * .5 + .5) * uv.zw, px = uv.zw / (2 * a.zw);
        float m = b.y > .5 ? 1 : b.z;
        if (retro.w > .5) m = velho == (retro.z > .5); else if (velho) m = 1;    // na troca, cada ponto mostra o conteúdo do seu tema
        float4 o = contB.SampleLevel(linha, t, 0);
        if (m < 1) {
            float sobe = 9 * e * px.y, m2 = m * m * (3 - 2 * m);
            o = contA.SampleLevel(linha, t + float2(0, sobe * m2), 0) * (1 - m2) + contB.SampleLevel(linha, t - float2(0, sobe * (1 - m2)), 0) * m2;
        }
        if (velho) r = lerp(r, float4(saturate(col), 1), b.w);      // janela é opaca: a de cima cobre a de baixo
        float som = 0;
        som += contB.SampleLevel(linha, t + px * float2(-1.5, -2.5) * e, 0).a + contB.SampleLevel(linha, t + px * float2(1.5, -2.5) * e, 0).a;
        som += contB.SampleLevel(linha, t + px * float2(0, -1) * e, 0).a + contB.SampleLevel(linha, t + px * float2(0, 1.5) * e, 0).a;
        som *= velho ? 0 : lerp(.06, .10, tema) * b.w;         // sombra suave do texto
        r.rgb *= 1 - som; r.a = r.a * (1 - som) + som;
        o *= b.w;
        r = r * (1 - o.a) + o;
        [loop] for (int n = 0; n < 8; n += 4) {
            [branch] if (i != (int)A[n + 2].y) continue;
            float2 bloco = retro.y * .5;       // no 98 cada ponto do desenho ocupa um quadradinho inteiro
            float4 v = (velho ? anel98(A[n], A[n + 1], A[n + 2], A[n + 3], ((floor((p - a.xy + a.zw) / bloco) + .5) * bloco - a.zw) / a.zw) : anelIa(A[n], A[n + 1], A[n + 2], A[n + 3], q, A[n].z / a.z, tema)) * b.w;
            r = r * (1 - v.a) + v;
        }
    }
    return r;
}
