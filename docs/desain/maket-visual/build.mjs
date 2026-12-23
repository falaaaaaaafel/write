// PROTOTIPE, SEKALI PAKAI. Pertanyaan: arah visual mana untuk pengolah kata dengan
// ribbon ala Word plus "lapisan struktur" di halaman? Tiga varian lewat ?variant=A|B|C.
// Jalankan: node build.mjs <folder node_modules>
import fs from 'node:fs';
import path from 'node:path';
const nm = process.argv[2];
const ic = (n, w = 'regular') => {
  const f = path.join(nm, '@phosphor-icons/core/assets', w, w === 'regular' ? `${n}.svg` : `${n}-${w}.svg`);
  return fs.readFileSync(f, 'utf8').replace('<svg ', '<svg class="i" aria-hidden="true" ');
};
const font = (fam, dir) => {
  const b = fs.readFileSync(path.join(nm, '@fontsource-variable', dir, 'files', `${dir}-latin-wght-normal.woff2`)).toString('base64');
  return `@font-face{font-family:"${fam}";src:url(data:font/woff2;base64,${b}) format("woff2");font-weight:200 900}`;
};
const fonts = [['Hanken', 'hanken-grotesk'], ['Figtree', 'figtree'], ['Geist', 'geist'], ['SourceSerif', 'source-serif-4'], ['Literata', 'literata'], ['Newsreader', 'newsreader']].map(a => font(...a)).join('\n');

// ---------- ribbon Home, susunan kelompok sama dengan Word ----------
const btn = (n, w, o = {}) => `<button class="b ${o.on ? 'on' : ''} ${o.c || ''}" title="${o.t || n}">${ic(n, w)}${o.dd ? ic('caret-down', 'bold').replace('class="i"', 'class="i dd"') : ''}</button>`;
const ribbon = (w, fontName) => `
<div class="ribbon">
  <div class="g"><div class="gc col">${btn('arrow-u-up-left', w, { t: 'Undo' })}${btn('arrow-u-up-right', w, { t: 'Redo' })}</div><span class="gl">Undo</span></div>
  <div class="g"><div class="gc"><button class="big c1">${ic('clipboard-text', w)}<span>Paste</span></button>
    <div class="col sm"><button class="t c1">${ic('scissors', w)}Cut</button><button class="t c1">${ic('copy', w)}Copy</button><button class="t c1">${ic('paint-brush', w)}Format Painter</button></div></div><span class="gl">Clipboard</span></div>
  <div class="g"><div class="gc col rows">
    <div class="r"><span class="combo w1">${fontName}${ic('caret-down', 'bold')}</span><span class="combo w2">11${ic('caret-down', 'bold')}</span>${btn('text-aa', w, { t: 'Change Case', dd: 1 })}${btn('eraser', w, { t: 'Clear Formatting' })}</div>
    <div class="r">${btn('text-b', 'bold', { t: 'Bold' })}${btn('text-italic', w, { t: 'Italic' })}${btn('text-underline', w, { t: 'Underline', dd: 1 })}${btn('text-strikethrough', w)}${btn('text-subscript', w)}${btn('text-superscript', w)}${btn('highlighter-circle', w, { c: 'c3', dd: 1 })}${btn('palette', w, { c: 'c4', dd: 1 })}</div></div><span class="gl">Font</span></div>
  <div class="g"><div class="gc col rows">
    <div class="r">${btn('list-bullets', w, { c: 'c2', dd: 1 })}${btn('list-numbers', w, { c: 'c2', dd: 1 })}${btn('tree-structure', w, { c: 'c2', dd: 1 })}${btn('text-outdent', w, { c: 'c2' })}${btn('text-indent', w, { c: 'c2' })}${btn('sort-ascending', w)}${btn('paragraph', w)}</div>
    <div class="r">${btn('text-align-left', w, { on: 1 })}${btn('text-align-center', w)}${btn('text-align-right', w)}${btn('text-align-justify', w)}${btn('arrows-down-up', w, { dd: 1 })}${btn('paint-bucket', w, { c: 'c3', dd: 1 })}${btn('grid-four', w, { dd: 1 })}</div></div><span class="gl">Paragraph</span></div>
  <div class="g grow"><div class="gc styles">
    <button class="st"><b class="s-n">Body text</b><i>Normal</i></button>
    <button class="st"><b class="s-n tight">Body text</b><i>No Spacing</i></button>
    <button class="st on"><b class="s-h1">Heading</b><i>Heading 1</i></button>
    <button class="st"><b class="s-h2">Heading</b><i>Heading 2</i></button>
    <button class="st"><b class="s-t">Title</b><i>Title</i></button>
    <button class="st"><b class="s-q">Quotation</b><i>Quote</i></button>
  </div><span class="gl">Styles</span></div>
  <div class="g"><div class="gc col sm"><button class="t">${ic('magnifying-glass', w)}Find</button><button class="t">${ic('swap', w)}Replace</button><button class="t">${ic('cursor-text', w)}Select</button></div><span class="gl">Editing</span></div>
  <div class="g last"><div class="gc"><button class="big struct on">${ic('stack', w === 'regular' ? 'fill' : w)}<span>Structure</span></button></div><span class="gl">Reveal</span></div>
</div>`;
const tabs = `<nav class="tabs">${['File', 'Home', 'Insert', 'Draw', 'Design', 'Layout', 'References', 'Mailings', 'Review', 'View', 'Help'].map(t => `<button class="${t === 'Home' ? 'on' : ''}">${t}</button>`).join('')}</nav>`;
const acts = w => `<div class="acts"><button>${ic('chat-circle-text', w)}Comments</button><button>${ic('pencil-simple', w)}Editing${ic('caret-down', 'bold').replace('class="i"', 'class="i dd"')}</button><button class="pri">${ic('share-network', w)}Share</button></div>`;
const win = `<div class="win"><span>${ic('minus')}</span><span>${ic('square')}</span><span>${ic('x')}</span></div>`;
const status = `<footer class="status"><span>Page 14 of 62</span><span>Section 2</span><span>18,240 words</span><span>English (United States)</span><span class="sp"></span><span>Focus</span><span>Print Layout</span><span class="zoom"><i></i></span><span>100%</span></footer>`;

// ---------- ilustrasi vektor: zonasi mangrove ----------
const tree = (x, y, s, a, b) => `<g transform="translate(${x} ${y}) scale(${s})"><path d="M0 0C-3-14-2-30 0-44M0-6C-7-3-11 3-13 12M0-6C7-3 11 3 13 12M0-10C-4-4-6 4-6 12M0-10C4-4 6 4 6 12M0-26C-6-32-10-36-14-38M0-30C6-36 10-40 13-42" fill="none" stroke="${b}" stroke-width="2.4" stroke-linecap="round"/><ellipse cx="-13" cy="-44" rx="17" ry="11" fill="${a}"/><ellipse cx="13" cy="-48" rx="18" ry="12" fill="${a}"/><ellipse cx="0" cy="-58" rx="19" ry="12" fill="${a}"/><ellipse cx="-5" cy="-61" rx="9" ry="5" fill="#fff" opacity=".16"/></g>`;
const art = (k, vb) => `<svg class="art" viewBox="${vb}" preserveAspectRatio="xMidYMid slice" role="img" aria-label="Mangrove zones from sea to land">
<defs><linearGradient id="sk${k}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#d9ecf3"/><stop offset="1" stop-color="#f6efe0"/></linearGradient><linearGradient id="wa${k}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5fb1bf"/><stop offset="1" stop-color="#20697d"/></linearGradient></defs>
<rect width="420" height="250" fill="url(#sk${k})"/><circle cx="332" cy="52" r="20" fill="#f3c66b"/>
<path d="M0 118C60 92 120 106 176 96S300 72 420 88V250H0Z" fill="#bcd8cf"/><path d="M120 132C190 108 260 120 320 104S390 98 420 100V250H120Z" fill="#94c0ae"/>
<path d="M60 200C140 186 220 168 300 152S390 138 420 136V250H40Z" fill="#a98660"/><path d="M60 208C150 196 230 178 310 162S395 148 420 146V250H40Z" fill="#8a6a49"/>
<path d="M0 172H176C140 190 100 204 60 214L40 250H0Z" fill="url(#wa${k})"/><path d="M0 172H176" stroke="#e9f7f8" stroke-width="2"/><path d="M12 186H92M22 200H70M8 214H46" stroke="#fff" stroke-opacity=".4" stroke-width="2" stroke-linecap="round"/>
${tree(118, 186, .72, '#4f9a7d', '#5a4531')}${tree(160, 180, .86, '#3f8a6d', '#5a4531')}${tree(214, 172, 1, '#2f7a5f', '#4d3a29')}${tree(262, 163, 1.12, '#276b53', '#4d3a29')}${tree(322, 151, 1.22, '#1f5b48', '#43321f')}${tree(382, 142, 1.3, '#1a4d3f', '#43321f')}
</svg>`;
const fig = (k, vb) => `<figure data-fig>${art(k, vb)}<figcaption><b>Figure 2.1</b> Zones from open water to dry land</figcaption></figure>`;
const p1 = `Planting fails most often because seedlings are placed at the wrong height, not because the wrong nursery was used. Before any species is chosen, the shoreline has to be read as a slope with a rhythm: how long each part stays under water, and how often it dries.`;
const p2 = `Three bands are usually visible. The seaward band floods on nearly every tide and suits pioneers with breathing roots. The middle band floods on ordinary high tides, and the landward band only on the highest ones.`;
const p3 = `Walk the slope at low tide and mark where each band begins. A line of stakes and a phone camera are enough for a first survey, provided the same points are photographed again after the next spring tide.`;
const p3s = `Walk the slope at low tide and mark where each band begins. A line of stakes and a phone camera are enough for a first survey.`;
const p4 = `<i>Avicennia</i> and <i>Sonneratia</i> tolerate long flooding and loose sediment, so they are planted first along the outer edge.`;
const p5 = `<i>Rhizophora</i> holds the middle band with its prop roots. <i>Bruguiera</i> follows on firmer ground, where flooding is brief.`;
const p6 = `Mixed rows recover better after storms than a single species, because roots of different depth hold different layers.`;
const table = `<table><thead><tr><th>Band</th><th>Flooding</th><th>Ground</th><th>First choice</th><th>Follow-up</th></tr></thead><tbody>
<tr><td>Seaward</td><td>Nearly every tide</td><td>Loose mud</td><td>Avicennia</td><td>Sonneratia</td></tr>
<tr><td>Middle</td><td>Ordinary high tides</td><td>Soft mud</td><td>Rhizophora</td><td>Ceriops</td></tr>
<tr><td>Landward</td><td>Highest tides only</td><td>Firm clay</td><td>Bruguiera</td><td>Xylocarpus</td></tr></tbody></table>`;
const hdr = r => `<header class="ph" data-hdr><span>Coastal Restoration Handbook</span><span>${r}</span></header>`;

// ---------- A: rel tepi, satu halaman besar, tenang ----------
const A = `<section class="v A">
<div class="bar"><div class="qa"><span class="logo">${ic('file-text', 'fill')}</span><span class="auto"><i></i>AutoSave</span>${btn('floppy-disk')}</div><div class="ttl">Coastal Restoration Handbook<small>Saved to this computer</small></div><label class="find">${ic('magnifying-glass')}Search commands and text<kbd>Alt+Q</kbd></label>${win}</div>
<div class="tabrow">${tabs}${acts('regular')}</div>${ribbon('regular', 'Source Serif 4')}
<main><div class="stage"><aside class="rail" data-rail></aside>
<article class="page">${hdr('Chapter 2')}
<div class="sec s1" data-sec="Section 2|A4 portrait, one column"><h1><span>2</span>Planting along a tidal gradient</h1><p>${p1}</p>${fig('a', '0 34 420 158')}<p data-anchor>${p2}</p><h2><span>2.1</span>Reading the shoreline</h2><p>${p3s}</p></div>
<div class="brk"><span>Section break, same page</span></div>
<div class="sec s2" data-sec="Section 3|Two columns"><div class="cols"><h2><span>2.2</span>Choosing species</h2><p>${p4}</p><p>${p5}</p><p>${p6}</p></div></div></article>
<aside class="notes"><div class="note n-h" data-nh>${ic('link')}<b>Header</b>Same as Section 1</div><div class="note n-a" data-na>${ic('anchor')}<b>Figure 2.1</b>Moves with this paragraph</div></aside>
<svg class="wires"></svg></div></main>${status}</section>`;

// ---------- B: berwarna, ikon duotone, bidang section di halaman, miniatur ----------
const mini = (n, cls, body, on) => `<button class="mini ${cls} ${on ? 'on' : ''}"><span class="pg">${body}</span><em>${n}</em></button>`;
const ln = (n, w = 100) => Array.from({ length: n }, (_, i) => `<u style="width:${i === n - 1 ? 60 : w}%"></u>`).join('');
const B = `<section class="v B">
<div class="bar"><div class="qa"><span class="logo">${ic('file-text', 'fill')}</span>${btn('floppy-disk', 'duotone')}</div>${tabs}<label class="find">${ic('magnifying-glass', 'bold')}Search<kbd>Alt+Q</kbd></label>${acts('duotone')}${win}</div>
${ribbon('duotone', 'Literata')}
<main><aside class="nav"><h3>Coastal Restoration Handbook</h3>
<div class="ns c-a"><b>Section 1</b><div>${mini('i', '', '<s></s>' + ln(2))}${mini('ii', '', ln(6))}</div></div>
<div class="ns c-b"><b>Section 2</b><div>${mini('13', '', '<s></s>' + ln(4))}${mini('14', '', '<s></s>' + ln(2) + '<q></q>' + ln(2), 1)}</div></div>
<div class="ns c-c"><b>Section 3</b><div>${mini('15', 'two', ln(8))}${mini('16', 'two', ln(8))}</div></div>
<div class="ns c-a"><b>Section 4, landscape</b><div>${mini('17', 'land', '<s></s><q class="t"></q>')}</div></div></aside>
<div class="stage"><article class="page">
<div class="zone z1"><span class="flag">${ic('rows', 'duotone')}Section 2<small>Portrait, one column</small></span>${hdr('Chapter 2')}<span class="chip ch-h" data-nh>${ic('link', 'bold')}Header follows Section 1</span>
<h1><span>2</span>Planting along a tidal gradient</h1><p>${p1}</p><div class="duo"><div><p data-anchor>${p2}</p><p>${p3}</p></div>${fig('b', '70 8 330 242')}</div></div>
<div class="tear"><span>${ic('scissors', 'duotone')}Section break, same page</span></div>
<div class="zone z2"><span class="flag">${ic('columns', 'duotone')}Section 3<small>Two columns</small></span><div class="cols"><h2><span>2.2</span>Choosing species</h2><p>${p4}</p><p>${p5}</p><p>${p6}</p></div></div>
</article><span class="chip ch-a" data-na>${ic('anchor', 'bold')}Figure 2.1 moves with this paragraph</span><svg class="wires"></svg></div></main>${status}</section>`;

// ---------- C: studio gelap, halaman berdampingan dalam bingkai section ----------
const C = `<section class="v C">
<div class="bar"><div class="qa"><span class="logo">${ic('file-text', 'fill')}</span><span class="ttl">Coastal Restoration Handbook</span></div>${tabs}${acts('regular')}${win}</div>
<div class="float">${ribbon('regular', 'Newsreader')}</div>
<main><div class="stage">
<div class="frame f1"><div class="fh"><b>Section 2</b><span>A4 portrait</span><span>One column</span><span>Pages 13 to 14</span></div><article class="page">${hdr('Chapter 2')}<h1><span>2</span>Planting along a tidal gradient</h1><p>${p1}</p>${fig('c', '0 24 420 170')}<p data-anchor>${p2}</p><h2><span>2.1</span>Reading the shoreline</h2><p>${p3}</p></article></div>
<div class="gap"><span>${ic('line-segments')}Section break<br>next page</span></div>
<div class="frame f2"><div class="fh"><b>Section 3</b><span>A4 landscape</span><span>Two columns</span><span>Page 15</span></div><article class="page land">${hdr('Chapter 2')}<h2><span>2.2</span>Choosing species</h2><p class="cap"><b>Table 2.1</b> Bands and suitable species</p>${table}<div class="cols"><p>${p4}</p><p>${p5}</p><p>${p6}</p></div></article></div>
<span class="tag t-h" data-nh>${ic('link')}Same header</span><span class="tag t-a" data-na>${ic('anchor')}Anchored here</span><svg class="wires"></svg></div></main>${status}</section>`;

const css = fs.readFileSync(new URL('./style.css', import.meta.url), 'utf8');
const js = fs.readFileSync(new URL('./app.js', import.meta.url), 'utf8');
fs.writeFileSync(new URL('./maket.html', import.meta.url), `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>PROTOTYPE - visual directions</title><style>${fonts}\n${css}</style></head><body>${A}${B}${C}
<div class="switch"><button id="prev">&#8592;</button><span id="lab"></span><button id="next">&#8594;</button></div><script>${js}</script></body></html>`);
console.log('ok');
