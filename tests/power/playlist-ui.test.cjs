const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
const source = fs.readFileSync(path.join(__dirname, '../../src/power/playlist.js'), 'utf8');

function fixture({ failSecondCopy = false, modern = false } = {}) {
  const calls = [];
  let onChange, click, copyCount = 0;
  class Element {
    constructor() { this.style = { display: '' }; this.isConnected = true; this.dataset = {}; this.textContent = ''; }
    setAttribute() {}
    addEventListener() {}
    remove() { this.isConnected = false; }
    closest() { return null; }
    matches() { return false; }
    querySelectorAll() { return []; }
  }
  class Row extends Element {
    constructor(index) { super(); this.index = index; this.video = 'same'; this.textContent = 'same video'; }
    closest(selector) {
      if (selector.startsWith('ytd-playlist-video-renderer,')) return this;
      if (modern && selector.startsWith('ytd-playlist-video-list-renderer,')) return this;
      return null;
    }
    matches(selector) { return !modern && selector === 'ytd-playlist-video-renderer'; }
    querySelector(selector) {
      if (selector === '#index') return modern ? null : { textContent: String(this.index) };
      if (selector.startsWith('a[')) return this.video ? { href: `https://www.youtube.com/watch?v=${this.video}${modern ? `&list=source&index=${this.index}` : ''}` } : null;
    }
    prepend(box) { this.box = box; box.closest = () => this; }
  }
  const rows = [new Row(1), new Row(2)];
  const nodes = Object.fromEntries(['input[type=search]', '.destination', '.status', '.count', '.confirmation', '.confirmation-text', '[data-action=cancel]'].map(key => [key, new Element()]));
  nodes['input[type=search]'].value = '';
  nodes['.destination'].value = 'destination';
  const shadow = { querySelector: key => nodes[key], addEventListener: (name, fn) => { if (name === 'click') click = fn; } };
  const root = new Element();
  root.querySelectorAll = selector => selector.startsWith('ytd-playlist-video-renderer,') ? rows : [];
  const document = { documentElement: root, body: { append() {} }, addEventListener() {}, createElement(tag) {
    const el = new Element();
    if (tag === 'div') el.attachShadow = ({ mode }) => { assert.equal(mode, 'closed'); return shadow; };
    return el;
  } };
  const location = { pathname: '/playlist', href: 'https://www.youtube.com/playlist?list=source' };
  const ctx = { settings: { playlistTools: true }, signal: new AbortController().signal, onChange(fn) { onChange = fn; fn([root]); }, request: async message => {
      calls.push(message);
      if (message.type === 'playlist:list') return { ok: true, data: { items: rows.map((row, i) => ({ id: `item-${i}`, snippet: { position: i, resourceId: { videoId: 'same' } } })) } };
      if (message.type === 'playlist:insert') {
        copyCount++;
        if (failSecondCopy && copyCount === 2) return { ok: false, error: 'Copy denied' };
        return { ok: true, data: { id: `copy-${copyCount}`, snippet: { playlistId: 'destination', resourceId: { videoId: 'same' } } } };
      }
      return { ok: true, data: {} };
    } };
  const context = { URL, AbortController, Element, document, location, DT: { register: (name, mount) => mount(ctx) } };
  vm.runInNewContext(source, context);
  return { rows, calls, nodes, change: node => onChange([node]), click: (action, isTrusted = true) => click({ target: { dataset: { action } }, isTrusted }) };
}

test('failed copy leaves all originals in place', async () => {
  const f = fixture({ failSecondCopy: true });
  await f.click('all');
  await f.click('move');
  assert.equal(f.calls.length, 0);
  assert.match(f.nodes['.confirmation-text'].textContent, /2 selected videos from playlist source to playlist destination/);
  await f.click('confirm');
  assert.deepEqual(f.calls.map(call => call.type), ['playlist:list', 'playlist:insert', 'playlist:insert']);
  assert.match(f.nodes['.status'].textContent, /Copy denied/);
  assert.ok(f.calls.every(call => call.playlistId === 'source'));
});

test('duplicate video IDs resolve to distinct playlist item IDs', async () => {
  const f = fixture();
  await f.click('all');
  await f.click('remove', false);
  assert.equal(f.calls.length, 0);
  await f.click('remove');
  await f.click('confirm', false);
  assert.equal(f.calls.length, 0);
  await f.click('confirm');
  assert.deepEqual(f.calls.filter(call => call.type === 'playlist:remove').map(call => call.data.itemId), ['item-0', 'item-1']);
});

test('modern lockups use URL positions and reject unavailable rows', async () => {
  const f = fixture({ modern: true });
  await f.click('all');
  await f.click('remove');
  await f.click('confirm');
  assert.deepEqual(f.calls.filter(call => call.type === 'playlist:remove').map(call => call.data.itemId), ['item-0', 'item-1']);
  const unavailable = fixture({ modern: true });
  unavailable.rows[0].video = null;
  await unavailable.click('all');
  await unavailable.click('remove');
  assert.match(unavailable.nodes['.status'].textContent, /no readable video ID/);
  assert.equal(unavailable.calls.length, 0);
});

test('recycled rows lose their previous selection', async () => {
  const f = fixture();
  await f.click('all');
  assert.equal(f.rows[0].box.checked, true);
  f.rows[0].video = 'replacement';
  f.change(f.rows[0]);
  assert.equal(f.rows[0].box.checked, false);
  assert.equal(f.rows[1].box.checked, true);
});
