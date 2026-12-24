// PROTOTYPE, THROWAWAY. Question: which iOS-flavoured skin for the Write window, with the ribbon
// arranged like Word? Three variants on one page: ?variant=A|B|C|D&screen=home|menu|dialog.
// Run: node build.mjs <node_modules folder> <folder with page pictures> <out.html>
import fs from 'node:fs';
import path from 'node:path';
const [nm, shots, out] = process.argv.slice(2);
const b64 = f => fs.readFileSync(f).toString('base64');
const cache = {};
const ic = (n, w = 'regular') => cache[n + w] ??= fs
  .readFileSync(path.join(nm, '@phosphor-icons/core/assets', w, w === 'regular' ? `${n}.svg` : `${n}-${w}.svg`), 'utf8')
  .replace('<svg ', '<svg class="i" aria-hidden="true" ');
const pic = n => `data:image/png;base64,${b64(path.join(shots, n + '.png'))}`;
const font = `@font-face{font-family:Inter;src:url(data:font/woff2;base64,${b64(path.join(nm, '@fontsource-variable/inter/files/inter-latin-wght-normal.woff2'))}) format("woff2");font-weight:100 900}`;

// Each skin picks the weight of its icons. The commands and their order are the same everywhere.
const skins = {
  A: { name: 'Floating islands', w: 'regular' },
  B: { name: 'Grouped cards', w: 'fill' },
  C: { name: 'Tinted glass', w: 'duotone' },
  // Chosen: A, with the tiles of B, the ground of C and the dialog of B.
  D: { name: 'Chosen', w: 'regular' },
};
const caret = ic('caret-down', 'bold').replace('class="i"', 'class="i dd"');

let skin = 'A';
const tile = w => skin === 'D' ? 'fill' : w;
function home(w) {
  const b = (n, o = {}) => `<button class="b ${o.on ? 'on' : ''} ${o.c || ''}" aria-label="${o.t || n}" ${o.off ? 'disabled' : ''}>${ic(n, o.w || w)}${o.bar ? `<u style="background:${o.bar}"></u>` : ''}</button>${o.dd ? `<button class="b chev" aria-label="More">${caret}</button>` : ''}`;
  const big = (n, l, c) => `<button class="big ${c}"><span class="tile">${ic(n, tile(w))}</span><span>${l}</span></button>`;
  const t = (n, l, c, off) => `<button class="t ${c}" ${off ? 'disabled' : ''}><span class="tile">${ic(n, w)}</span>${l}</button>`;
  const st = (cls, s, l, on) => `<button class="st ${on ? 'on' : ''}"><b class="${cls}">${s}</b><i>${l}</i></button>`;
  const lw = w === 'duotone' ? 'regular' : w === 'fill' ? 'bold' : 'regular';
  return `<div class="ribbon">
  <section class="g"><div class="gc"><div class="col">${b('arrow-u-up-left', { t: 'Undo', w: lw })}${b('arrow-u-up-right', { t: 'Redo', w: lw, off: 1 })}</div></div><h3>Undo</h3></section>
  <section class="g"><div class="gc">${big('clipboard-text', 'Paste', 'blue')}<div class="col gap">${t('scissors', 'Cut', 'blue', 1)}${t('copy', 'Copy', 'blue', 1)}</div></div><h3>Clipboard</h3></section>
  <section class="g"><div class="gc col">
    <div class="r"><span class="combo" style="width:146px">Aptos Display${caret}</span><span class="combo" style="width:62px">14${caret}</span><span class="set">${b('text-aa', { t: 'Grow Font', w: lw })}${b('text-t', { t: 'Shrink Font', w: lw })}${b('eraser', { t: 'Clear Formatting', w: lw })}</span></div>
    <div class="r"><span class="set">${b('text-b', { t: 'Bold', on: 1, w: 'bold' })}${b('text-italic', { t: 'Italic', w: lw })}${b('text-underline', { t: 'Underline', dd: 1, w: lw })}${b('text-strikethrough', { t: 'Strikethrough', w: lw })}${b('text-subscript', { t: 'Subscript', w: lw })}${b('text-superscript', { t: 'Superscript', w: lw })}</span><span class="set">${b('highlighter', { t: 'Highlight', c: 'orange', dd: 1, bar: '#ffd60a' })}${b('text-a-underline', { t: 'Font Colour', c: 'pink', dd: 1, bar: '#ff3b30', w: lw })}</span></div></div><h3>Font</h3></section>
  <section class="g"><div class="gc col">
    <div class="r"><span class="set">${b('list-bullets', { t: 'Bullets', c: 'green', dd: 1, w: lw })}${b('list-numbers', { t: 'Numbering', c: 'green', dd: 1, on: 1, w: lw })}${b('tree-structure', { t: 'Multilevel List', c: 'green', dd: 1, w: lw })}</span><span class="set">${b('text-outdent', { t: 'Decrease Indent', c: 'green', w: lw })}${b('text-indent', { t: 'Increase Indent', c: 'green', w: lw })}</span></div>
    <div class="r"><span class="set">${b('text-align-left', { t: 'Align Left', on: 1, w: lw })}${b('text-align-center', { t: 'Center', w: lw })}${b('text-align-right', { t: 'Align Right', w: lw })}${b('text-align-justify', { t: 'Justify', w: lw })}</span><span class="set">${b('arrows-down-up', { t: 'Line Spacing', dd: 1, w: lw })}</span></div></div><h3>Paragraph</h3></section>
  <section class="g grow"><div class="gc styles">${st('sn', 'Body text', 'Normal')}${st('sn', 'Body text', 'No Spacing')}${st('s1', 'Heading', 'Heading 1')}${st('s2', 'Heading', 'Heading 2', 1)}${st('s3', 'Heading', 'Heading 3')}<button class="b chev" aria-label="All styles">${caret}</button></div><h3>Styles</h3></section>
  <section class="g"><div class="gc col gap">${t('magnifying-glass', 'Find', 'purple')}${t('swap', 'Replace', 'purple')}${t('selection-all', 'Select All', 'purple')}</div><h3>Editing</h3></section>
</div>`;
}

function picture(w) {
  const big = (n, l, c, o = {}) => `<button class="big ${c} ${o.open ? 'open' : ''}"><span class="tile">${ic(n, tile(w))}</span><span>${l}${o.dd ? caret : ''}</span></button>`;
  const t = (n, l, c, off) => `<button class="t ${c}" ${off ? 'disabled' : ''}><span class="tile">${ic(n, w)}</span>${l}</button>`;
  const num = (n, l, v) => `<label class="num"><span class="t green"><span class="tile">${ic(n, w === 'fill' ? 'bold' : w)}</span>${l}</span><span class="combo step" style="width:104px">${v}<span class="ud">${ic('caret-up', 'bold')}${ic('caret-down', 'bold')}</span></span></label>`;
  return `<div class="ribbon">
  <section class="g"><div class="gc">${big('images', 'Change Picture…', 'orange')}<div class="col gap">${t('arrow-counter-clockwise', 'Reset Size', 'orange')}${t('subtitles', 'Alt Text…', 'orange')}</div></div><h3>Picture</h3></section>
  <section class="g"><div class="gc">${big('picture-in-picture', 'Position', 'purple', { dd: 1 })}${big('article', 'Wrap Text', 'purple', { dd: 1, open: 1 })}<div class="col gap">${t('stack-plus', 'Bring Forward', 'purple', 1)}${t('stack-minus', 'Send Backward', 'purple')}</div><div class="col gap">${t('arrow-line-up', 'Bring to Front', 'purple', 1)}${t('arrow-line-down', 'Send to Back', 'purple')}</div></div><h3>Arrange</h3></section>
  <section class="g"><div class="gc col gap">${num('arrows-vertical', 'Height', '4.2 cm')}${num('arrows-horizontal', 'Width', '7 cm')}</div><h3>Size</h3></section>
</div>`;
}

const scene = (kind) => {
  const L = (x, y, l) => `<rect x="${x}" y="${y}" width="${l}" height="2" rx="1" fill="var(--ln)"/>`;
  const rows = [4, 10, 16, 22, 28, 34];
  const P = (x, y, o = 1) => `<g opacity="${o}"><rect x="${x}" y="${y}" width="22" height="16" rx="3.5" fill="#ff9f0a"/><path d="M${x + 3} ${y + 13}l5-6 4 4 3-3 4 5z" fill="#fff"/><circle cx="${x + 16}" cy="${y + 5}" r="1.7" fill="#fff"/></g>`;
  const by = {
    line: rows.filter(y => y < 5 || y > 22).map(y => L(2, y, 52)).join('') + L(2, 18, 10) + L(38, 18, 16) + P(14, 6),
    square: rows.map(y => y > 8 && y < 30 ? L(2, y, 13) + L(43, y, 11) : L(2, y, 52)).join('') + P(18, 12),
    top: L(2, 4, 52) + L(2, 34, 52) + P(18, 12),
    behind: P(18, 12, .45) + rows.map(y => L(2, y, 52)).join(''),
    front: rows.map(y => L(2, y, 52)).join('') + P(18, 12),
  };
  return `<svg class="scene" viewBox="0 0 56 40" width="56" height="40" aria-hidden="true">${by[kind]}</svg>`;
};
const menu = `<div class="menu" role="menu">${[
  ['line', 'In Line with Text', 'Moves along with the words, like a letter'],
  ['square', 'Square', 'Text flows around it', 1],
  ['top', 'Top and Bottom', 'Text stays above and below'],
  ['behind', 'Behind Text', 'Lies under the words'],
  ['front', 'In Front of Text', 'Covers the words'],
].map(([k, l, d, on]) => `<button role="menuitemradio" class="mi ${on ? 'on' : ''}"><span class="ck">${on ? ic('check', 'bold') : ''}</span>${scene(k)}<span class="ml"><b>${l}</b><i>${d}</i></span></button>`).join('')}</div>`;

const field = (l, v, o = {}) => `<div class="row"><span>${l}</span>${o.html || `<span class="val">${v}${o.step ? `<span class="ud">${ic('caret-up', 'bold')}${ic('caret-down', 'bold')}</span>` : ic('caret-up-down', 'bold')}</span>`}</div>`;
const dialog = `<div class="veil"></div><div class="dialog" role="dialog" aria-label="Page Setup">
  <header><button class="cancel">Cancel</button><h2>Page Setup</h2><button class="ok">Done</button></header>
  <div class="form">
    <h4>Paper</h4><div class="grp">${field('Size', 'A4')}${field('Orientation', '', { html: `<span class="seg"><button class="on">${ic('rectangle', 'regular').replace('class="i"', 'class="i tall"')}Portrait</button><button>${ic('rectangle')}Landscape</button></span>` })}</div>
    <h4>Margins</h4><div class="grp two">${field('Top', '2.54 cm', { step: 1 })}${field('Bottom', '2.54 cm', { step: 1 })}${field('Left', '2.54 cm', { step: 1 })}${field('Right', '2.54 cm', { step: 1 })}</div>
    <h4>Header and Footer</h4><div class="grp">${field('Different first page', '', { html: '<span class="switch on"></span>' })}${field('Different odd and even pages', '', { html: '<span class="switch"></span>' })}</div>
  </div>
  <footer><button class="cancel">Cancel</button><button class="ok">OK</button></footer></div>`;

const thumb = (n, l, on, wide) => `<figure class="${on ? 'on' : ''} ${wide ? 'wide' : ''}"><span><img src="${pic(n)}" alt=""></span><figcaption>${l}</figcaption></figure>`;
const sect = (c, i, l, n, body, now) => `<div class="sec ${c} ${now ? 'now' : ''}"><h4><span class="dot">${ic(i, 'fill')}</span>${l}<em>${n}</em></h4><div class="ths">${body}</div></div>`;
const side = `<aside class="side"><header><h2>Pages</h2><em>5</em></header><div class="secs">
  ${sect('s-blue', 'file', 'Section 1', 2, thumb('t1', 'i') + thumb('t2', 'ii'))}
  ${sect('s-green', 'file', 'Section 2', 1, thumb('t3', '1', 1), 1)}
  ${sect('s-orange', 'columns', 'Sections 3 and 4', 1, thumb('t4', '2'))}
  ${sect('s-blue', 'rectangle', 'Section 5, landscape', 1, thumb('t5', '3', 0, 1))}
</div></aside>`;

const page = (v, screen) => {
  const { w } = skins[v], onPic = screen !== 'home';
  skin = v;
  const tabs = ['File', 'Home', 'Insert', 'Layout', 'View', ...(onPic ? ['Picture Format'] : [])];
  return `<div class="win v${v === 'D' ? 'A vD' : v}" data-screen="${screen}">
  <div class="top"><div class="lead"><span class="app">${ic('file-text', 'fill')}</span><button class="b rnd" aria-label="Save">${ic('floppy-disk', w)}</button></div>
    <nav class="tabs">${tabs.map(t => `<button class="${t === (onPic ? 'Picture Format' : 'Home') ? 'on' : ''}">${t}</button>`).join('')}</nav>
    <div class="title"><b>coastal-handbook.docx</b><span>Edited</span></div></div>
  ${onPic ? picture(w) : home(w)}
  <div class="body">${side}<main><div class="page" style="background-image:url(${pic(onPic ? 'page-pic' : 'page')})"></div></main></div>
  <div class="status"><span class="st-l"><span>Page 3 of 5</span><span>Section 2 of 5</span><span>823 words</span></span><span class="zoom">${ic('minus', 'bold')}<span class="sl"><u></u></span>${ic('plus', 'bold')}<span class="pc">100%</span></span></div>
  ${screen === 'menu' ? menu : ''}${screen === 'dialog' ? dialog : ''}</div>`;
};
const css = fs.readFileSync(new URL('./style.css', import.meta.url), 'utf8');
const all = Object.keys(skins).flatMap(v => ['home', 'menu', 'dialog'].map(s => `<template id="${v}-${s}">${page(v, s)}</template>`)).join('');
fs.writeFileSync(out, `<!doctype html><html lang="en"><meta charset="utf-8"><title>Write, iOS skins (prototype)</title><style>${font}${css}</style><div id="root"></div>
<div id="switch"><button data-d="-1">←</button><span></span><button data-d="1">→</button><button data-s>screen</button></div>${all}
<script>const names=${JSON.stringify(Object.fromEntries(Object.entries(skins).map(([k, s]) => [k, s.name])))},vs=Object.keys(names),ss=['home','menu','dialog'];const q=new URLSearchParams(location.search);let v=q.get('variant')||'A',s=q.get('screen')||'home';
const show=()=>{root.replaceChildren(document.getElementById(v+'-'+s).content.cloneNode(true));document.querySelector('#switch span').textContent=v+': '+names[v]+', '+s;history.replaceState(0,'','?variant='+v+'&screen='+s+(q.has('bare')?'&bare':''))};
const go=d=>{v=vs[(vs.indexOf(v)+d+vs.length)%vs.length];show()};document.querySelectorAll('#switch [data-d]').forEach(b=>b.onclick=()=>go(+b.dataset.d));document.querySelector('[data-s]').onclick=()=>{s=ss[(ss.indexOf(s)+1)%3];show()};
addEventListener('keydown',e=>{if(e.key==='ArrowRight')go(1);if(e.key==='ArrowLeft')go(-1);if(e.key===' ')document.querySelector('[data-s]').click()});if(q.has('bare'))document.getElementById('switch').remove();show()</script></html>`);
