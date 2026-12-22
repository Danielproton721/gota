# Gera recursos/gota.ico: uma gota de vidro entortando listras; a única cor é a do prisma. Só precisa do Pillow.
from math import *
from multiprocessing import Pool
from PIL import Image
N = 512
sat = lambda v: 0. if v < 0 else 1. if v > 1 else v
def ss(a, b, v): t = sat((v - a) / (b - a)); return t * t * (3 - 2 * t)
ANG = -.36
MINI, ZOOM = 0, 1.                                                     # MINI: sem listras, gota preta (até 64 px)
def listra(u, k):                                                        # listras pretas com borda macia
    v = abs((u / .36 + .02) % 1 - .5) * .36; m = .092; return ss(m + k, m - k, v)
def fundo(x, y, k=.004):
    b = .985 - .075 * sat((y + 1) / 2)                                   # branco pérola, sem cor
    return b if MINI else b + (.055 - b) * listra(y * cos(ANG) - x * sin(ANG), k)
def quadrado(x, y, h=.90, r=.42, n=2.6):
    qx, qy = abs(x) - h + r, abs(y) - h + r
    return min(max(qx, qy), 0) + (max(qx, 0) ** n + max(qy, 0) ** n) ** (1 / n) - r
def gota(x, y):                                                          # cápsula desigual: gota com ponta macia
    r1, r2, h = .43 * ZOOM, .035 * ZOOM, .80 * ZOOM; px, py = abs(x), -(y - .20 * ZOOM); b = (r1 - r2) / h; a = sqrt(1 - b * b); k = -px * b + py * a
    return hypot(px, py) - r1 if k < 0 else hypot(px, py - h) - r2 if k > a * h else px * a + py * b - r1
def normal(f, x, y, e=.004):
    gx, gy = f(x + e, y) - f(x - e, y), f(x, y + e) - f(x, y - e); m = hypot(gx, gy) + 1e-9; return gx / m, gy / m
E = 2 / N
def ponto(x, y):
    q = quadrado(x, y); A = sat(.5 - q / E)
    if A <= 0: return (0, 0, 0, 0)
    d = gota(x, y); cob = sat(.5 - d / E); t = -q
    som = .62 * exp(-(max(gota(x - .035, y - .075), 0) / .10)) * (1 - cob)
    foco = .55 * exp(-(((x - .16) / .20) ** 2 + ((y - .70) / .07) ** 2))  # a luz que a gota concentra na sombra
    v0 = fundo(x, y); v0 = v0 * (1 - som) + foco * som; v0 -= .10 * exp(-(t / .010) ** 2)
    c = [v0] * 3
    if cob > 0:
        gx, gy = normal(gota, x, y); t = max(-d, 0); W = max(.03, min(.40, -gota(0, y))); v = sat(1 - t / W); h = max(1 - v ** 4, 1e-4) ** .25
        inc = v ** 2.2 / max(h ** 3, .05); sn = inc / sqrt(1 + inc * inc); prof = W * (1.0 + .95 * h)
        a1, a2 = max(-(gx * .55 + gy * .83), 0) ** 2, max(gx * .55 + gy * .83, 0) ** 2.2
        f = (t - .012) / .12; u, w = (x + .17) * cos(.5) + (y - .06) * sin(.5), ((y - .06) * cos(.5) - (x + .17) * sin(.5)) * .5
        br = ss(1, .55, hypot(u, w) / .088)
        for i, (n, k) in enumerate(((1.31, .14), (1.42, .47), (1.56, .80))):
            z = tan(asin(sn) - asin(sn / n)) * prof
            g = .07 + .10 * sat(y + .3) if MINI else fundo(x - gx * z, y - gy * z, .012) * .93 + .05
            g *= 1 - .50 * exp(-t / .05) * (1 - .9 * a2)                   # borda escura do vidro contra o branco
            g += exp(-((f - k) / .21) ** 2) * (a2 * (.95 if MINI else .70) + a1 * .12) + exp(-(t / .011) ** 2) * (.25 + .7 * a2 + .6 * a1) + exp(-t / .10) * .30 * a2
            c[i] = c[i] * (1 - cob) + sat(g + br) * cob
    return (*c, A)
def linha(a):
    global MINI, ZOOM
    j, MINI, ZOOM = a; return bytes(int(sat(v) * 255 + .5) for i in range(N) for v in ponto((i + .5) / N * 2 - 1, (j + .5) / N * 2 - 1))
if __name__ == '__main__':
    with Pool(4) as p: grande, mini = (Image.frombytes('RGBA', (N, N), b''.join(p.map(linha, [(j, *k) for j in range(N)], 16))) for k in ((0, 1.), (1, 1.34)))
    grande.save('recursos/gota.png')
    ims = [(grande if t > 64 else mini).resize((t, t), Image.LANCZOS) for t in (256, 128, 64, 48, 40, 32, 24, 20, 16)]
    ims[0].save('recursos/gota.ico', sizes=[i.size for i in ims], append_images=ims[1:])
