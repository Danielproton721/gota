/** Curva suave que passa por todos os pontos [segundo, valor] sem passar do ponto (cúbica monótona). */
export const curva = (t: number, p: [number, number][]): number => {
  const n = p.length;
  if (t <= p[0][0]) return p[0][1];
  if (t >= p[n - 1][0]) return p[n - 1][1];
  let i = 0;
  while (t > p[i + 1][0]) i++;
  const inc = (k: number) => (p[k + 1][1] - p[k][1]) / (p[k + 1][0] - p[k][0]);
  const tan = (k: number) => {
    if (k === 0 || k === n - 1) return 0;
    const [a, b] = [inc(k - 1), inc(k)];
    return a * b <= 0 ? 0 : (2 * a * b) / (a + b);
  };
  const h = p[i + 1][0] - p[i][0];
  const u = (t - p[i][0]) / h;
  const [u2, u3] = [u * u, u * u * u];
  return (2 * u3 - 3 * u2 + 1) * p[i][1] + (u3 - 2 * u2 + u) * h * tan(i) + (-2 * u3 + 3 * u2) * p[i + 1][1] + (u3 - u2) * h * tan(i + 1);
};

export const passo = (t: number, a: number, b: number) => {
  const u = Math.min(1, Math.max(0, (t - a) / (b - a)));
  return u * u * u * (u * (6 * u - 15) + 10);
};

/** Quando cada tomada entra na linha do tempo, em segundos. */
export const ENTRA = { mesa: 2.9, estilos: 12.0, vidro: 19.45, vista: 27.75, fecho: 36.6 };
/** Duração das viradas de tela, com o centro no corte. */
export const VIRA = { flipY: [11.75, 12.75], lado: [19.45, 20.45], flipX: [27.4, 28.4] } as const;
