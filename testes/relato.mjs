// Confere a função do formulário com um GitHub de mentira: node testes/relato.mjs
import assert from 'node:assert/strict';
import { POST, monta, puro } from '../site/api/relato.mjs';
let feitas = [], quebra = false, chamadas = [];
globalThis.fetch = async (url, op = {}) => { chamadas.push([op.method || 'GET', url, op.headers.Authorization]);
  if (quebra) return new Response('{}', { status: 401 });
  if (op.method === 'POST') { const i = { ...JSON.parse(op.body), number: feitas.length + 1, html_url: `https://github.com/x/issues/${feitas.length + 1}`, created_at: new Date().toISOString() }; feitas.unshift(i); return Response.json(i, { status: 201 }); }
  return Response.json(feitas.slice(0, 40)); };
const manda = async (corpo, origem = 'https://gota.test') => { const r = await POST(new Request('https://gota.test/api/relato', { method: 'POST', headers: { ...(origem && { origin: origem }), host: 'gota.test', 'x-forwarded-host': 'gota.test' }, body: typeof corpo === 'string' ? corpo : JSON.stringify(corpo) })); return [r.status, await r.json()]; };
const bom = { titulo: 'O relógio some', relato: 'Abri um jogo e o relógio sumiu.', pc: { versao: '1.4.0', windows: '22631', tema: 'Liquid Glass', video: 'NVIDIA GeForce RTX 3050', telas: '2' } };

delete process.env.GITHUB_RELATOS; assert.deepEqual(await manda(bom), [503, { erro: 'sem_chave' }]);
process.env.GITHUB_RELATOS = 'teste';
let [s, r] = await manda(bom); assert.equal(s, 201); assert.equal(r.numero, 1); assert.deepEqual(feitas[0].labels, ['relato']); assert.match(feitas[0].body, /- Placa de vídeo: NVIDIA GeForce RTX 3050\n- Monitores: 2/);
[s, r] = await manda(bom); assert.deepEqual([s, r.numero, feitas.length], [200, 1, 1], 'clique repetido não cria outra');
for (const o of [null, 'https://outro.test', 'null', 'lixo']) assert.equal((await manda(bom, o))[0], 403);
assert.equal((await manda('{quebrado'))[0], 400); assert.equal((await manda('null'))[0], 400); assert.equal((await manda('"a"'))[0], 400); assert.equal((await manda({ titulo: 'oi', relato: 'x' }))[0], 400); assert.equal((await manda({ titulo: { a: 1 }, relato: [1] }))[0], 400); assert.equal((await manda('x'.repeat(13000)))[0], 413);
chamadas = []; assert.deepEqual(await manda({ ...bom, site: 'spam' }), [200, { ok: true }]); assert.equal(chamadas.length, 0, 'robô não chega ao GitHub');
// nada do que a pessoa escreve vira menção, imagem, link disfarçado ou HTML
const m = monta({ titulo: ' Oi\n@alguem\u0007 ', relato: 'veja @fulano #12 ![x](http://a.b) <img src=x> `a`\n\u202Efim', pc: { versao: '1.4.0; drop', video: '<b>x</b>', telas: '2' } });
assert.equal(m.title, 'Oi @alguem'); assert.ok(!/@\w|#\d|[^\\]!\[|[^\\]<img|[^\\]`|\u202e/.test(m.body), m.body); assert.ok(!m.body.includes('drop') && !m.body.includes('<b>')); assert.match(m.body, /- Monitores: 2/); assert.equal(puro('a_b'), 'a\\_b');
assert.equal(monta({ titulo: 'á'.repeat(500), relato: 'é'.repeat(9000) }).title.length, 100);
for (let i = 0; i < 9; i++) assert.equal((await manda({ ...bom, relato: bom.relato + i }))[0], 201); assert.deepEqual(await manda({ ...bom, relato: bom.relato + 'z' }), [429, { erro: 'cheio' }], '10 por hora');
feitas = Array.from({ length: 40 }, (_, i) => ({ number: i, title: 't' + i, body: '', html_url: '', created_at: new Date(Date.now() - 5 * 36e5).toISOString() })); assert.equal((await manda(bom))[0], 429, '40 por dia');
feitas = []; quebra = true; const erro = console.error; console.error = () => {}; assert.deepEqual(await manda(bom), [502, { erro: 'github' }]); console.error = erro;
console.log('formulário de bug ok');
