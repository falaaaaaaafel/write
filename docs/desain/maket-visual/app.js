const names = { A: 'Rel tepi', B: 'Bidang warna', C: 'Studio gelap' };
const q = new URLSearchParams(location.search);
let cur = names[q.get('variant')] ? q.get('variant') : 'A';
if (q.get('bar') === '0') document.querySelector('.switch').style.display = 'none';
const box = (el, o) => { const r = el.getBoundingClientRect(); return { l: r.left - o.left, r: r.right - o.left, t: r.top - o.top, b: r.bottom - o.top, w: r.width, h: r.height }; };
function draw() {
  const v = document.querySelector('.v.' + cur), st = v.querySelector('.stage'), o = st.getBoundingClientRect();
  const svg = v.querySelector('.wires'); let h = '';
  const F = box(v.querySelector('[data-fig]'), o), P = box(v.querySelector('[data-anchor]'), o), na = v.querySelector('[data-na]'), nh = v.querySelector('[data-nh]');
  const H = box(v.querySelector('[data-hdr]'), o), pg = box(v.querySelector('.page'), o);
  if (cur === 'A') {
    na.style.top = P.t + 'px'; nh.style.top = H.t - 4 + 'px';
    const rail = v.querySelector('[data-rail]');
    rail.innerHTML = [...v.querySelectorAll('[data-sec]')].map((s, i) => { const b = box(s, o), [t, d] = s.dataset.sec.split('|'); return `<div class="rs r${i + 1}" style="top:${b.t}px;height:${b.h}px"><b>${t}</b>${d}</div>`; }).join('');
    h += `<path class="wa" d="M${F.r} ${F.t + F.h * .5}H${pg.r - 26}Q${pg.r - 18} ${F.t + F.h * .5} ${pg.r - 18} ${F.t + F.h * .5 + 8}V${P.t + 4}Q${pg.r - 18} ${P.t + 12} ${pg.r - 10} ${P.t + 12}H${pg.r + 24}"/><circle class="wa d" cx="${F.r}" cy="${F.t + F.h * .5}" r="4"/>`;
    h += `<path class="wh" d="M${H.r + 6} ${H.t + 8}H${pg.r + 24}"/>`;
  }
  if (cur === 'B') {
    na.style.left = pg.r - 34 + 'px'; na.style.top = F.t + 24 + 'px'; const N = box(na, o), y = P.t + P.h * .42;
    h += `<path class="wa" d="M${P.r + 6} ${y}C${P.r + 16} ${y} ${F.l - 12} ${y - 24} ${F.l} ${y - 24}"/><circle class="wa d" cx="${P.r + 6}" cy="${y}" r="5"/><circle class="wa d" cx="${F.l}" cy="${y - 24}" r="5"/><path class="wa" d="M${F.r} ${N.t + N.h / 2}H${N.l}"/><circle class="wa d" cx="${F.r}" cy="${N.t + N.h / 2}" r="5"/>`;
  }
  if (cur === 'C') {
    const pages = [...v.querySelectorAll('.page')].map(e => box(e, o)), hs = [...v.querySelectorAll('[data-hdr]')].map(e => box(e, o));
    const y1 = hs[0].t + 5, y2 = hs[1].t + 5, m = (pages[0].r + pages[1].l) / 2;
    h += `<path class="wh" d="M${hs[0].r + 4} ${y1}C${m} ${y1} ${m} ${y2} ${hs[1].l - 4} ${y2}"/><circle class="wh d" cx="${hs[0].r + 4}" cy="${y1}" r="3.5"/><circle class="wh d" cx="${hs[1].l - 4}" cy="${y2}" r="3.5"/>`;
    nh.style.left = m + 'px'; nh.style.top = (y1 + y2) / 2 + 'px';
    const x = pages[0].l; na.style.left = x - 2 + 'px'; na.style.top = P.t + 8 + 'px';
    h += `<path class="wa" d="M${F.l} ${F.t + F.h * .4}C${x - 34} ${F.t + F.h * .4} ${x - 34} ${P.t + 8} ${P.l - 4} ${P.t + 8}"/><circle class="wa d" cx="${F.l}" cy="${F.t + F.h * .4}" r="3.5"/><circle class="wa d" cx="${P.l - 4}" cy="${P.t + 8}" r="3.5"/>`;
  }
  svg.innerHTML = h;
}
function show() { document.querySelectorAll('.v').forEach(e => e.classList.toggle('show', e.classList.contains(cur))); document.getElementById('lab').textContent = cur + ' (' + names[cur] + ')'; draw(); }
function go(d) { const k = Object.keys(names); cur = k[(k.indexOf(cur) + d + k.length) % k.length]; q.set('variant', cur); try { history.replaceState(null, '', '?' + q); } catch { } show(); }
document.getElementById('prev').onclick = () => go(-1); document.getElementById('next').onclick = () => go(1);
addEventListener('keydown', e => { if (e.key === 'ArrowLeft') go(-1); if (e.key === 'ArrowRight') go(1); });
addEventListener('resize', draw); document.fonts.ready.then(show); show();
