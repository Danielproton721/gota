// Recebe o formulário de relatar.html e cria uma issue no GitHub, para quem relata não precisar de conta.
// A chave fica na variável GITHUB_RELATOS, no Vercel, e só precisa de "Issues: Read and write" neste repositório.
const REPO = 'Danielproton721/gota', ETIQUETA = 'relato', POR_HORA = 10, POR_DIA = 40;
const SERVE = { versao: /^\d{1,3}\.\d{1,3}\.\d{1,3}$/, windows: /^\d{5}$/, tema: /^(Liquid Glass|Windows Vista)$/, video: /^[\p{L}\d .,()/+®™-]{2,60}$/u, telas: /^\d{1,2}$/ };
const NOME = { versao: 'Gota', windows: 'Windows (compilação)', tema: 'Tema', video: 'Placa de vídeo', telas: 'Monitores' };

const responde = (status, corpo) => Response.json(corpo, { status, headers: { 'Cache-Control': 'no-store' } });
const texto = (v, max) => (typeof v === 'string' ? v : '').normalize('NFC').replace(/\r\n?/g, '\n').replace(/[^\P{C}\n]/gu, '').trim().slice(0, max);
/** O que a pessoa escreveu sai como texto puro: sem imagem, link disfarçado, menção a alguém ou referência a outra issue. */
export const puro = t => t.replace(/[\\`*_{}[\]<>|~!]/g, '\\$&').replace(/[@#]/g, '$&\u200b');

export function monta(d) {
  const titulo = texto(d.titulo, 100).replace(/\s+/g, ' '), relato = texto(d.relato, 3000);
  if (titulo.length < 5 || relato.length < 10) return null;
  const pc = Object.keys(SERVE).flatMap(k => { const v = texto(d.pc?.[k], 60); return SERVE[k].test(v) ? [`- ${NOME[k]}: ${puro(v)}`] : []; });
  return { title: titulo, body: `${puro(relato)}\n\n---\n${pc.length ? pc.join('\n') + '\n\n' : ''}Enviado pelo formulário do site.`, labels: [ETIQUETA] };
}

export async function POST(req) {
  let origem; try { origem = new URL(req.headers.get('origin')).host; } catch { origem = ''; }
  if (!origem || origem !== (req.headers.get('x-forwarded-host') || req.headers.get('host'))) return responde(403, { erro: 'origem' });
  let d; try { const cru = await req.text(); if (cru.length > 12000) return responde(413, { erro: 'grande' }); d = JSON.parse(cru); } catch { return responde(400, { erro: 'formato' }); }
  if (!d || typeof d !== 'object') return responde(400, { erro: 'formato' });
  if (d.site) return responde(200, { ok: true });          // campo escondido: só robô preenche
  const issue = monta(d); if (!issue) return responde(400, { erro: 'curto' });
  const chave = process.env.GITHUB_RELATOS; if (!chave) return responde(503, { erro: 'sem_chave' });
  const git = (caminho, op) => fetch(`https://api.github.com/repos/${REPO}/issues${caminho}`, { ...op, signal: AbortSignal.timeout(8000), headers: { Authorization: `Bearer ${chave}`, Accept: 'application/vnd.github+json', 'X-GitHub-Api-Version': '2022-11-28', 'User-Agent': 'gota-relatos' } });
  try {
    // o próprio GitHub serve de contador: segura enxurrada sem precisar de banco
    const r = await git(`?labels=${ETIQUETA}&state=all&sort=created&direction=desc&per_page=${POR_DIA}`); if (!r.ok) throw Error(`lista ${r.status}`);
    const antes = await r.json(), desde = h => antes.filter(i => Date.now() - Date.parse(i.created_at) < h * 36e5).length;
    const igual = antes.find(i => i.title === issue.title && i.body === issue.body); if (igual) return responde(200, { ok: true, numero: igual.number, url: igual.html_url });
    if (desde(1) >= POR_HORA || desde(24) >= POR_DIA) return responde(429, { erro: 'cheio' });
    const n = await git('', { method: 'POST', body: JSON.stringify(issue) }); if (!n.ok) throw Error(`cria ${n.status}`);
    const i = await n.json(); return responde(201, { ok: true, numero: i.number, url: i.html_url });
  } catch (e) { console.error('relato:', e.message); return responde(502, { erro: 'github' }); }
}
