{
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const root = document.documentElement, calm = matchMedia('(prefers-reduced-motion:reduce)');
const keep = (k, v) => { try { if (v === undefined) return localStorage.getItem(k); localStorage.setItem(k, v); } catch { return null; } };

// Idioma: el que elegiste antes, o el del navegador, o español.
const codes = IDIOMAS.map(x => x[0]);
let li = codes.indexOf(keep('fluify-idioma')); if (li < 0) li = (navigator.languages || []).map(x => codes.indexOf(x.slice(0, 2).toLowerCase())).find(i => i >= 0) ?? 0;
const t = (k, o = {}) => (TEXTOS[k]?.[li] ?? k).replace(/\{(\w*)\}/g, (_, p) => o[p] ?? '');

// Discos inventados para la demo: nombre, artista, color y canciones con su duración.
const A = [
  ['Marea baja', 'Lila Serrano', '#155e68', [['Sal en las manos', 214], ['Muelle norte', 187], ['Marea baja', 243]]],
  ['Kilómetro cero', 'Los Andenes', '#7a2f24', [['Ruta de noche', 198], ['Kilómetro cero', 232], ['Estación vacía', 205]]],
  ['Jardín eléctrico', 'Nube Sur', '#1b5a32', [['Clorofila', 221], ['Jardín eléctrico', 256], ['Raíz', 190]]],
  ['Habitación 9', 'Marta Quiroga', '#4c2c70', [['Persianas', 176], ['Habitación 9', 211], ['Lámpara', 194]]],
  ['Satélite', 'Órbita Doble', '#1f3a75', [['Señal débil', 233], ['Satélite', 247], ['Lado oscuro', 262]]],
  ['Pan y ruido', 'Cuatro Esquinas', '#6b4707', [['Vereda', 164], ['Pan y ruido', 182], ['Feria', 195]]],
  ['Glaciar', 'Inés Aldao', '#2a6679', [['Grieta', 229], ['Glaciar', 274], ['Azul viejo', 238]]],
  ['Último baile', 'Club Neptuno', '#76204d', [['Pista vacía', 216], ['Último baile', 248], ['Neón y sal', 207]]],
];
const S = A.flatMap((al, i) => al[3].map(([n, d], j) => ({ id: i * 3 + j, i, n, d, a: al[1], al: al[0] })));
const pic = i => `<img src="img/p${i}.jpg" alt="">`;
const mm = s => Math.floor(s / 60) + ':' + String(Math.floor(s % 60)).padStart(2, '0');

const st = { lay: 'Riel', th: 'negro', id: 2, t: 74, on: true, vol: 70, likes: new Set([2, 7, 13, 22]), fila: [6, 13, 20, 3, 7, 9, 22] };

const line = (d, s = 20, w = 1.9) => `<svg width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${d}"/></svg>`;
const solid = (d, s = 20) => `<svg width="${s}" height="${s}" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="${d}"/></svg>`;
const PLAY = 'M7 4.500v15l12.500-7.500z', PAUSE = 'M6.500 4.500h4v15h-4zM13.500 4.500h4v15h-4z', PREV = 'M19 5v14L8.500 12zM7.500 5H5v14h2.500z', NEXT = 'M5 5v14l10.500-7zM16.500 5H19v14h-2.500z';
const HEART = 'M12 20S4 15 4 9.200A4.300 4.300 0 0 1 12 7a4.300 4.300 0 0 1 8 2.200C20 15 12 20 12 20z';

// Piezas de la app
const tr = () => `<button class="ib" data-do="prev" aria-label="${t('prev')}">${solid(PREV)}</button><button class="pl" data-do="play"></button><button class="ib" data-do="next" aria-label="${t('next')}">${solid(NEXT)}</button>`;
const heart = s => `<button class="ib cora" data-like="${s.id}" aria-pressed="${st.likes.has(s.id)}" aria-label="${t('gusta')}: ${s.n}">${line(HEART)}</button>`;
const row = (s, end = heart(s), k = 0) => `<div class="fila" data-row="${s.id}" style="animation-delay:${k * 40}ms"><button data-play="${s.id}" aria-label="${t('play')}: ${s.n}, ${s.a}"><span class="tapa">${pic(s.i)}</span><span><b class="el">${s.n}</b><small class="el">${s.a}</small></span></button>${end}</div>`;
const cover = '<span class="tapa" data-cov></span>', prog = '<div class="barra"><i data-p></i></div>', time = '<div class="tiempo"><span data-now></span><span data-len></span></div>';
const names = '<h5 class="el" data-n></h5><small class="el" data-a></small>';
const queue = () => `<div class="caja cola"><div class="rollo"><h3>${t('fila')}</h3><div data-fila></div></div></div>`;
const songs = [13, 7, 22, 3, 16, 2, 19, 9, 11];
const VIEWS = {
  Riel: () => `<div class="caja columna">${A.map((a, i) => `<button data-play="${i * 3 + 1}" aria-label="${t('play')}: ${a[0]}"><span class="tapa">${pic(i)}</span></button>`).join('')}</div>
    <div class="caja"><div class="rollo"><h3>${t('volver')}</h3><div class="estante">${[4, 1, 6, 2, 7, 0, 3].map(i => `<button data-play="${i * 3 + 1}" data-alb="${i}">${pic(i)}<span class="el">${A[i][0]}</span></button>`).join('')}</div><h3>${t('gusta')}</h3>${songs.map(k => row(S[k])).join('')}</div></div>
    <div class="caja suena">${cover}<div>${names}${prog}${time}<div class="tr">${tr()}</div></div><div class="rollo"><h3>${t('fila')}</h3><div data-fila></div></div></div>`,
  Bloques: () => `<div class="caja gran">${cover}<div><div style="width:100%"><small>${t('sonando')}</small><h5 data-n></h5><small data-a></small></div></div></div>
    ${[[6, '1/4/2/5', 'b1'], [1, '2/4/3/5', 'b2']].map(([i, g, c]) => `<button class="bl ${c}" style="grid-area:${g}" data-play="${i * 3 + 1}">${pic(i)}<span class="el">${A[i][0]}</span></button>`).join('')}${queue()}
    <div class="caja gus"><h3>${t('gusta')}</h3><div class="minis">${[0, 2, 4, 7].map(i => `<span class="tapa">${pic(i)}</span>`).join('')}</div></div>
    ${[2, 7, 3, 5].map((i, k) => `<button class="bl b${3 + k}" data-play="${i * 3 + 1}">${pic(i)}<span class="el">${A[i][0]}</span></button>`).join('')}
    <div class="isla">${cover}<span><b class="el" data-n style="display:block"></b><small class="el" data-a></small></span><span class="tr">${tr()}</span><span>${prog}</span></div>`,
  Escenario: () => `<div class="caja foro">${cover}<div>${names}${prog}${time}<div class="tr">${tr()}</div></div></div>
    <div class="caja biblio"><div class="rollo"><h3>${t('biblio')}</h3>${A.map((a, i) => row({ ...S[i * 3 + 1], n: a[0] }, '')).join('')}</div></div>
    <div class="caja"><div class="rollo"><h3>${t('gusta')}</h3>${songs.map(k => row(S[k])).join('')}</div></div>${queue()}`,
};
const win = $('#win');
function layout() {
  win.innerHTML = `<div class="marco"><span class="marca">${$('#logo').innerHTML.replace(/<defs>.*<\/defs>|<g.*<\/g>/gs, '').replace(/^/, '<svg viewBox="0 0 512 512" width="24" height="24" aria-hidden="true">') + '</svg>'}Fluify</span><span class="cq" aria-hidden="true">${line('M5 12h14', 16)}${line('M5.500 5.500h13v13h-13z', 16)}${line('M5.500 5.500l13 13M18.500 5.500l-13 13', 16)}</span></div><div class="vista ${st.lay.toLowerCase()}">${VIEWS[st.lay]()}</div>`;
  $$('#lays button').forEach(b => b.setAttribute('aria-pressed', b.dataset.lay === st.lay));
  paint(false);
}

// Todo lo que muestra la canción actual, en cualquier parte de la página.
function paint(move = true) {
  const s = S[st.id];
  $$('[data-n]').forEach(e => { e.textContent = s.n; });
  $$('[data-a]').forEach(e => { e.textContent = s.a; });
  const nx = S[st.fila[0]]; $('[data-sigue]').innerHTML = `<span class="tapa">${pic(nx.i)}</span><span><small>${t('sigue')}</small><b class="el">${nx.n}</b><small class="el">${nx.a}</small></span>`;
  $$('[data-len]').forEach(e => { e.textContent = mm(s.d); });
  $$('[data-cov]').forEach(e => {
    if (e.dataset.cov === String(s.i)) return;
    const first = !e.firstChild; e.dataset.cov = s.i;
    const x = document.createElement('span'); x.innerHTML = pic(s.i); if (move && !first) x.className = 'abre'; e.append(x);
    setTimeout(() => { while (e.firstChild !== x && x.parentNode) e.firstChild.remove(); }, 1200);
  });
  $$('[data-row]').forEach(e => e.classList.toggle('va', +e.dataset.row === s.id && !e.closest('.biblio')));
  $$('[data-alb]').forEach(e => { const on = +e.dataset.alb === s.i; e.classList.toggle('va', on); });
  $$('[data-fila]').forEach(e => { e.innerHTML = st.fila.slice(0, 7).map(k => row(S[k], '')).join(''); });

  const wall = $('#pared'); wall.innerHTML = `<img src="img/b${s.i}.jpg" alt="">`;
  root.style.setProperty('--tinte', A[s.i][2]);
  button(); tick();
}
function button() {
  $$('[data-do=play]').forEach(e => { e.innerHTML = solid(st.on ? PAUSE : PLAY, 22); e.setAttribute('aria-label', t(st.on ? 'pause' : 'play')); });
  $('#vol').textContent = st.vol; $('#volW').style.transform = `scaleX(${st.vol / 100})`;
}
function tick() {
  const s = S[st.id];
  $$('[data-p]').forEach(e => { e.style.transform = `scaleX(${st.t / s.d})`; });
  $$('[data-now]').forEach(e => { e.textContent = mm(st.t); });
}
const past = [];
function play(id, keep) { if (!keep) past.push(st.id); st.id = id; st.t = 0; st.on = true; st.fila = st.fila.filter(k => k !== id); while (st.fila.length < 7) { const k = Math.floor(Math.random() * S.length); if (k !== id && !st.fila.includes(k)) st.fila.push(k); } paint(); wake(); snow(); }
const DO = {
  play() { st.on = !st.on; button(); wake(); snow(); },
  next() { play(st.fila[0]); },
  prev() { if (st.t > 4 || !past.length) { st.t = 0; tick(); } else play(past.pop(), true); },
  up() { st.vol = Math.min(100, st.vol + 5); button(); },
  down() { st.vol = Math.max(0, st.vol - 5); button(); },
  hide() { $('#gbar').classList.toggle('no'); },
};
setInterval(() => { if (st.on && !document.hidden) { st.t++; if (st.t >= S[st.id].d) DO.next(); else tick(); } }, 1000);

// Temas
const TH = [['negro', '#000'], ['blanco', '#fff'], ['vidrio-negro', 'linear-gradient(135deg,#6d7f78,#0a0c0b 60%)'], ['vidrio-blanco', 'linear-gradient(135deg,#fff 30%,#9fc4b4)']];
function mandos() {
  $('#lays').innerHTML = Object.keys(VIEWS).map(n => `<button data-lay="${n}">${t(n)}</button>`).join('');
  $('#temas').innerHTML = TH.map(([k, c]) => `<button data-th="${k}" aria-label="${t(k)}" title="${t(k)}" aria-pressed="${k === st.th}"><i style="background:${c}"></i></button>`).join('');
}
function dress(th, e) {
  if (th === st.th) return;
  const go = () => { st.th = root.dataset.t = th; $$('#temas button').forEach(b => b.setAttribute('aria-pressed', b.dataset.th === th)); };
  if (!document.startViewTransition || calm.matches) return go();
  const r = e.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2;
  root.style.setProperty('--vx', x + 'px'); root.style.setProperty('--vy', y + 'px');
  root.style.setProperty('--vr', Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y)) + 'px');
  const v = document.startViewTransition(go); [v.ready, v.finished].forEach(p => p.catch(() => {}));
}

// Teclas del modo juego
const keys = () => { $('#teclas').innerHTML = [['play', t('esp'), 'kPlay'], ['hide', 'F', 'kHide'], ['prev', '←', 'kPrev'], ['next', '→', 'kNext'], ['up', '↑', 'kUp'], ['down', '↓', 'kDown']].map(([d, k, n]) => `<button data-do2="${d}"><b>${t('ctrl')} + Alt + ${k}</b><small>${t(n)}</small></button>`).join(''); };
addEventListener('keydown', e => {
  if (!e.ctrlKey || !e.altKey) return;
  const d = { Space: 'play', ArrowRight: 'next', ArrowLeft: 'prev', ArrowUp: 'up', ArrowDown: 'down', KeyF: 'hide' }[e.code];
  if (d) { e.preventDefault(); DO[d](); }
});

// Mezclar: la misma idea que usa la app.
const pool = [0, 1, 2, 12, 13, 14, 21, 22, 23, 6, 7, 8], heard = new Set([1, 14, 21]);
const shuffle = a => { a = [...a]; for (let i = a.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [a[i], a[j]] = [a[j], a[i]]; } return a; };
const reps = a => a.filter((k, x) => x && S[k].i === S[a[x - 1]].i).length;
let plain, mine;
function mix() { plain = shuffle(pool); do mine = shuffle(pool.filter(k => !heard.has(k))); while (reps(mine)); mixed(); }
function mixed() {
  const draw = (a, box) => { box.innerHTML = a.map((k, x) => `<i style="animation-delay:${x * 35}ms" class="${heard.has(k) ? 'oyo' : ''} ${x && S[k].i === S[a[x - 1]].i ? 'rep' : ''}" title="${S[k].n}, ${S[k].a}">${pic(S[k].i)}</i>`).join(''); };
  draw(plain, $('#comun')); draw(mine, $('#mia'));
  $('#comunN').textContent = TEXTOS.comunN[li].replace('{}', reps(plain));
}
$('#mezclar').addEventListener('click', mix);

// Crossfade: dos pistas sobre la misma línea de tiempo, medio segundo por barra. Se mezclan en el centro.
const seg = $('#seg'), N = 56, from = S[1], to = S[7];
const lane = '<div class="pista">' + '<i></i>'.repeat(N) + '</div>';
$('#pistas').innerHTML = `<div class="junta"></div>${lane}${lane}<div class="cual sale">${pic(from.i)}${from.n}</div><div class="cual entra">${pic(to.i)}${to.n}</div>`;
function fade() {
  const long = +seg.value, a = N / 2 - long, w = long * 2; $('#segN').textContent = long === 1 ? t('seg1') : TEXTOS.segN[li].replace('{}', long);
  $('.junta').style.cssText = `left:${a / N * 100}%;width:${w / N * 100}%`;
  $$('.pista').forEach((p, up) => [...p.children].forEach((e, k) => {
    const x = Math.max(0, Math.min(1, (k + .5 - a) / w)), gain = up ? Math.sin(x * Math.PI / 2) : Math.cos(x * Math.PI / 2);
    const beat = .62 + .26 * Math.sin(k * (up ? 1.9 : 2.3)) + .12 * Math.sin(k * .73), v = beat * gain;
    e.style.transform = `scaleY(${v})`;
  }));
}
seg.addEventListener('input', fade);

// Letra inventada para la demo. Cada renglón dura lo suyo, y un clic salta ahí.
const words = [['Dejé la radio encendida', 3], ['por si volvías a hablar', 3], ['La noche gira despacio', 3], ['y no la quiero apagar', 3.500], ['Soy tu satélite', 2.500], ['doy otra vuelta más', 2.500], ['te sigo desde lejos', 2.500], ['con la misma canción', 4]];
let at = 2, until = 0, reading = false, timer = 0;
$('#letra').innerHTML = words.map(([w], i) => `<button data-ren="${i}">${w}</button>`).join('');
function verse(i) {
  at = i; $$('#letra button').forEach((b, k) => { b.className = k === i ? 'va' : k < i ? 'ya' : ''; });
  clearTimeout(timer); if (reading) timer = setTimeout(() => verse((i + 1) % words.length), words[i][1] * 1000);
}
const sees = new IntersectionObserver(([x]) => { reading = x.isIntersecting && !calm.matches; verse(at); }); sees.observe($('#letra'));

// Fiestas: en sus fechas, la página también se viste. La nieve cae mientras "suena" la música, como en la app.
const now = new Date(), xmas = now.getMonth() === 11 || (now.getMonth() === 0 && now.getDate() <= 6), next = now.getFullYear() + (now.getMonth() === 0 && now.getDate() <= 6 ? 0 : 1);
$('#fijo').textContent = String(next).slice(0, 3); $('#nuevo').textContent = next % 10; $('#viejo').textContent = (next - 1) % 10;
let flakes = xmas && keep('fluify-nieve') !== 'no', falling = false, then = 0;
const sn = $('#nieve'), sc = sn.getContext('2d'), bits = Array.from({ length: 70 }, () => ({ x: Math.random(), y: Math.random(), r: 1 + Math.random() * 2.400, v: .035 + Math.random() * .05, p: Math.random() * 7 }));
const eve = now.getMonth() === 0 || now.getDate() >= 28; // Los mismos dibujos que la app (fiestas.rs).
if (xmas) $('#logo').insertAdjacentHTML('beforeend', eve ? '<g id="gorro" transform="translate(138 -205) scale(17)"><path d="M3.500 17.500L15.500 3L20.500 21A11 11 0 0 1 3.500 17.500z" fill="#ffd36b"/><path d="M7.500 12.700Q12.500 16 18.700 14.600M11 8.500Q13.500 10 17 9" fill="none" stroke="#7a5cff" stroke-width="2.100"/><circle cx="15.500" cy="3" r="2.900" fill="#ff6b6b"/></g>'
  : '<g id="gorro" transform="translate(97 -189) scale(18.350)"><path d="M4.500 17.500C5 9.500 9 4 14.500 4c4 0 6.500 3 7 7.500-1.500-1.800-3-2.300-4.300-1.800C18.300 11.500 18.800 13 19 14.500z" fill="#e5484d"/><path d="M4.500 18.600L19 15" stroke="#f7fbff" stroke-width="4.200" stroke-linecap="round"/><circle cx="21.300" cy="12.400" r="2.500" fill="#f7fbff"/></g>');
function dressed() { $('#copos').hidden = !xmas; $('#copos').setAttribute('aria-checked', flakes); if (xmas) $('#gorro').style.display = flakes ? '' : 'none'; }
function fall(ms) {
  const dt = Math.min(50, ms - then) / 1000, w = sn.width, h = sn.height, k = Math.min(2, devicePixelRatio); then = ms; sc.clearRect(0, 0, w, h);
  falling = flakes && st.on && atTop && !document.hidden && !calm.matches; if (!flakes) return;
  sc.fillStyle = st.th.endsWith('blanco') ? '#8fa89dcc' : '#ffffffd9'; sc.beginPath();
  for (const b of bits) { b.y += b.v * dt; if (b.y > 1.020) { b.y = -.02; b.x = Math.random(); } const x = (b.x + Math.sin(ms / 2600 + b.p) * .012) * w, y = b.y * h; sc.moveTo(x + b.r * k, y); sc.arc(x, y, b.r * k, 0, 7); }
  sc.fill(); if (falling) requestAnimationFrame(fall);
}
let atTop = true;
function snow() { if (falling) return; falling = true; then = performance.now(); requestAnimationFrame(fall); }
const area = new ResizeObserver(() => { const k = Math.min(2, devicePixelRatio); sn.width = sn.clientWidth * k; sn.height = sn.clientHeight * k; snow(); }); area.observe(sn);
const top0 = new IntersectionObserver(([x]) => { atTop = x.isIntersecting; if (atTop) snow(); }); top0.observe(sn);
document.addEventListener('visibilitychange', snow);
$('#copos').addEventListener('click', () => { flakes = !flakes; keep('fluify-nieve', flakes ? 'si' : 'no'); dressed(); snow(); });
$('#ver').addEventListener('click', () => {
  const box = $('#fiesta'), sky = $('#cielo'); box.classList.remove('dale'); sky.innerHTML = ''; void box.offsetWidth; box.classList.add('dale');
  sky.innerHTML = [[22, 30, 1.200, '#ffd36b'], [78, 24, 1.500, '#5bea9c'], [50, 14, 1.900, '#ff8fb1'], [34, 20, 2.400, '#8fc7ff'], [68, 34, 2.700, '#ffd36b']].flatMap(([x, y, d, c]) => Array.from({ length: 18 }, (_, k) => { const a = k / 18 * 6.283, r = 80 + (k % 3) * 38; return `<i style="left:${x}%;top:${y}%;--c:${c};--d:${d}s;--x:${Math.cos(a) * r}px;--y:${Math.sin(a) * r}px"></i>`; })).join('');
});

// Capturas: la elegida se abre con la misma animación que las portadas.
const SHOTS = [['riel', () => `${t('Riel')}, ${t('negro').toLowerCase()}`], ['bloques', () => `${t('Bloques')}, ${t('vidrio-negro').toLowerCase()}`], ['escenario', () => `${t('Escenario')}, ${t('blanco').toLowerCase()}`], ['grande', () => t('capG')], ['menu', () => t('capM')]];
let shot = 0;
function shots() {
  $('#fotos').innerHTML = SHOTS.map(([f, n], i) => `<button data-foto="${i}" aria-pressed="${i === shot}"><img src="img/${f}.jpg" alt="" loading="lazy">${n()}</button>`).join('');
  $('#cuadro').lastElementChild.alt = SHOTS[shot][1]();
}
function show(i) {
  if (i === shot) return; shot = i; const im = new Image(); im.className = 'abre'; im.src = `img/${SHOTS[i][0]}.jpg`; im.alt = SHOTS[i][1]();
  const box = $('#cuadro'); im.decode().catch(() => {}).then(() => { if (shot !== i) return; box.append(im); setTimeout(() => { while (box.firstChild !== im && im.parentNode) box.firstChild.remove(); }, 1200); });
  $$('#fotos button').forEach((b, k) => b.setAttribute('aria-pressed', k === i));
}

document.addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b) return; const d = b.dataset;
  if (d.play) play(+d.play);
  else if (d.do || d.do2) DO[d.do || d.do2]();
  else if (d.lay) { st.lay = d.lay; layout(); }
  else if (d.th) dress(d.th, b);
  else if (d.ren) verse(+d.ren);
  else if (d.foto) show(+d.foto);
  else if (d.like) { const k = +d.like; st.likes.has(k) ? st.likes.delete(k) : st.likes.add(k); $$(`[data-like="${k}"]`).forEach(x => x.setAttribute('aria-pressed', st.likes.has(k))); }
});

const clock = () => { const d = new Date(); $('#hora').textContent = String(d.getHours()).padStart(2, '0') + ':' + String(d.getMinutes()).padStart(2, '0'); };
clock(); setInterval(clock, 5000);

// El logo Disco, con la onda en movimiento mientras hay música: entero arriba y como un sol al final.
// Como la app: si nada se mueve o no se ve, no dibuja.
const DISCS = [['#disco', 1, .36, .085, .022, .075], ['#alba', .5, .31, .06, .016, .06]].map(([q, tall, y, a1, a2, thick]) => ({ cv: $(q), cx: $(q).getContext('2d'), tall, y, a1, a2, thick, seen: false }));
let going = false, ph = 0, amp = 1, last = 0;
function disc({ cv, cx, y, a1, a2, thick }) {
  const w = cv.width, c = w / 2, g = cx.createLinearGradient(0, 0, w, w);
  g.addColorStop(0, '#8ff7bd'); g.addColorStop(.55, '#5bea9c'); g.addColorStop(1, '#22c48a');
  cx.clearRect(0, 0, w, w); cx.globalCompositeOperation = 'source-over'; cx.fillStyle = g; cx.beginPath(); cx.arc(c, c, w * .488, 0, 7); cx.fill();
  cx.globalCompositeOperation = 'destination-out'; cx.lineWidth = w * thick; cx.beginPath();
  for (let x = -10; x <= w + 10; x += 6) { const u = x / w; cx.lineTo(x, w * y + w * amp * (a1 * Math.sin(u * 6 - ph) + a2 * Math.sin(u * 13 - ph * 1.7))); }
  cx.stroke();
}
function loop(ms) {
  const dt = Math.min(50, ms - last) / 1000; last = ms;
  amp += ((st.on ? 1 : .35) - amp) * dt * 3; ph += dt * 1.1 * amp; const live = DISCS.filter(d => d.seen); live.forEach(disc);
  going = live.length > 0 && !document.hidden && !calm.matches && (st.on || amp > .36);
  if (going) requestAnimationFrame(loop);
}
function wake() { if (!going && !calm.matches && DISCS.some(d => d.seen)) { going = true; last = performance.now(); requestAnimationFrame(loop); } }
const size = new ResizeObserver(() => DISCS.forEach(d => { const w = Math.round(d.cv.clientWidth * Math.min(2, devicePixelRatio)); if (w !== d.cv.width || d.cv.height !== Math.round(w * d.tall)) { d.cv.width = w; d.cv.height = Math.round(w * d.tall); } disc(d); }));
const eye = new IntersectionObserver(es => { es.forEach(x => { DISCS.find(d => d.cv === x.target).seen = x.isIntersecting; }); wake(); });
DISCS.forEach(d => { size.observe(d.cv); eye.observe(d.cv); });
document.addEventListener('visibilitychange', wake);

// Descarga: la página le pregunta a GitHub cuál es la última versión publicada y apunta los botones a sus archivos.
// Si GitHub no contesta, los botones llevan a la página de esa versión. No hay que tocar nada al publicar otra.
const REPO = 'Heinrich23-1/fluify', SITE = `https://github.com/${REPO}`;
const ENDS = { win: '-instalador.exe', linux: '.AppImage' }, tux = /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent);
let last0 = null;
const mbs = n => (n / 1048576).toLocaleString(codes[li], { maximumFractionDigits: 1 }) + ' ' + t('mb');
function offer() {
  const got = k => last0?.files[k], sizes = [['win', 'Windows'], ['linux', 'Linux']].filter(([k]) => got(k)).map(([k, n]) => `${n}: ${mbs(got(k).size)}`).join(', ');
  $$('[data-baja]').forEach(a => { const k = a.dataset.baja === 'auto' ? (tux ? 'linux' : 'win') : a.dataset.baja; a.href = got(k)?.url || `${SITE}/releases/latest`; });
  $$('[data-estado]').forEach(e => { e.textContent = last0 ? t('dVer', { v: last0.v }) + (sizes && `. ${sizes}`) : t('dGit'); });
}
async function latest() {
  try { const c = JSON.parse(sessionStorage.getItem('fluify-version')); if (c && Date.now() - c.at < 6e5) { last0 = c; return offer(); } } catch { /* sin memoria: se pregunta */ }
  try {
    const r = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`); if (!r.ok) return;
    const d = await r.json(), files = {};
    for (const [k, end] of Object.entries(ENDS)) { const f = d.assets.find(x => x.name.endsWith(end) && x.browser_download_url.startsWith(SITE + '/')); if (f) files[k] = { url: f.browser_download_url, size: f.size }; }
    last0 = { v: String(d.tag_name).replace(/^v/, ''), files, at: Date.now() }; offer();
    try { sessionStorage.setItem('fluify-version', JSON.stringify(last0)); } catch { /* da igual */ }
  } catch { /* sin conexión: quedan los enlaces a GitHub */ }
}
if (tux) $$('.descarga').forEach(d => { const [w, l] = d.children; d.prepend(l); w.classList.add('claro'); l.classList.remove('claro'); });
if (/claude|anthropic/.test(location.hostname)) $$('[data-baja],[data-repo]').forEach(a => { a.target = '_blank'; a.rel = 'noopener'; });

// Menú de idiomas
const lb = $('#lang'), lm = $('#langs');
lm.innerHTML = IDIOMAS.map(([c, n], i) => `<button role="menuitemradio" lang="${c}" data-li="${i}" tabindex="-1">${n}${line('M5 12.500l4.500 4.500L19 7.500', 18, 2.600)}</button>`).join('');
const menu = (open, back) => { lm.hidden = !open; lb.setAttribute('aria-expanded', open); if (open) $('[aria-checked=true]', lm).focus({ preventScroll: true }); else if (back) lb.focus({ preventScroll: true }); };
lb.addEventListener('click', () => menu(lm.hidden));
lm.addEventListener('click', e => { const b = e.target.closest('button'); if (b) { li = +b.dataset.li; keep('fluify-idioma', codes[li]); menu(false, true); speak(); } });
lm.addEventListener('keydown', e => {
  const all = [...lm.children], i = all.indexOf(document.activeElement), to = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: all.length - 1 }[e.key];
  if (to !== undefined) { e.preventDefault(); all[(to + all.length) % all.length].focus(); } else if (e.key === 'Escape') menu(false, true); else if (e.key === 'Tab') menu(false);
});
document.addEventListener('pointerdown', e => { if (!lm.hidden && !e.target.closest('.idioma')) menu(false); });

// Pone toda la página en el idioma elegido.
function speak() {
  root.lang = codes[li]; $('#langN').textContent = innerWidth < 600 ? codes[li].toUpperCase() : IDIOMAS[li][1];
  $$('[data-i]').forEach(e => { e.innerHTML = t(e.dataset.i); });
  $$('[data-al]').forEach(e => e.setAttribute('aria-label', t(e.dataset.al))); $$('[data-alt]').forEach(e => { e.alt = t(e.dataset.alt); });
  lb.setAttribute('aria-label', `${t('idioma')}: ${IDIOMAS[li][1]}`); [...lm.children].forEach((b, i) => b.setAttribute('aria-checked', i === li));
  $('#feliz').textContent = TEXTOS.feliz[li].replace('{}', next);
  $$('[data-tr]').forEach(e => { e.innerHTML = tr(); });
  mandos(); keys(); mixed(); fade(); shots(); offer(); layout();
}
addEventListener('resize', () => { $('#langN').textContent = innerWidth < 600 ? codes[li].toUpperCase() : IDIOMAS[li][1]; });
dressed(); mix(); speak(); verse(at); wake(); latest();
}
