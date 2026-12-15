const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
const source = fs.readFileSync(path.join(__dirname, '../../src/power/feed.js'), 'utf8');

class Element {
  constructor(tag) { this.tag = tag; this.parentElement = null; this.children = []; this.attributes = new Map(); this.style = {}; this.textContent = ''; }
  get isConnected() { return this.tag === 'html' || !!this.parentElement?.isConnected; }
  append(node) { node.parentElement = this; this.children.push(node); }
  prepend(node) { node.parentElement = this; this.children.unshift(node); }
  remove() { if (this.parentElement) this.parentElement.children = this.parentElement.children.filter((item) => item !== this); this.parentElement = null; }
  matches(selector) { return selector.split(',').some((part) => part.trim() === this.tag); }
  closest(selector) { return this.matches(selector) ? this : this.parentElement?.closest(selector); }
  querySelectorAll(selector) { return this.children.flatMap((child) => [...(child.matches(selector) ? [child] : []), ...child.querySelectorAll(selector)]); }
  querySelector(selector) {
    if (selector.includes('bottom-panel')) return this.badge || null;
    if (selector.includes('resume-playback')) return this.progress || null;
    if (selector.includes('/shorts')) return this.short ? {} : null;
    return this.querySelectorAll(selector)[0] || null;
  }
  setAttribute(name, value) { this.attributes.set(name, value); }
  hasAttribute(name) { return this.attributes.has(name); }
  getAttribute(name) { return this.attributes.get(name) ?? null; }
  removeAttribute(name) { this.attributes.delete(name); }
}
function mount(settings, pathname) {
  const root = new Element('html');
  const doc = { documentElement: root, createElement: (tag) => new Element(tag), querySelector: () => null };
  let feature, changed;
  vm.runInNewContext(source, { DT: { register: (_, fn) => { feature = fn; } }, document: doc, location: { pathname, search: '' }, Element, URLSearchParams });
  const controller = new AbortController();
  const cleanup = feature({ settings, signal: controller.signal, onChange(fn) { changed = fn; fn([root]); } });
  return { root, update: (node) => changed([node]), cleanup };
}

test('watched badges apply on home but not search results', () => {
  for (const [pathname, hidden] of [['/', true], ['/results', false]]) {
    const f = mount({ hideWatched: true }, pathname);
    const card = new Element('ytd-video-renderer');
    card.badge = { getAttribute: () => null, textContent: 'Watched' };
    f.root.append(card); f.update(card);
    assert.equal(card.hasAttribute('data-dt-feed-hidden'), hidden);
    f.cleanup();
  }
});

test('Shorts guide entries are hidden without hiding mixed shelves', () => {
  const f = mount({ hideShorts: true }, '/');
  const entry = new Element('ytd-mini-guide-entry-renderer'); entry.short = true;
  const shelf = new Element('ytd-shelf-renderer');
  shelf.append(new Element('ytd-reel-item-renderer'));
  shelf.append(new Element('ytd-video-renderer'));
  f.root.append(entry); f.root.append(shelf); f.update(f.root);
  assert.equal(entry.hasAttribute('data-dt-feed-hidden'), true);
  assert.equal(shelf.hasAttribute('data-dt-feed-hidden'), false);
  f.cleanup();
});

test('detached hidden rows are released and restored before reuse', () => {
  const f = mount({ hideShorts: true }, '/');
  const card = new Element('ytd-video-renderer'); card.short = true;
  f.root.append(card); f.update(card);
  card.remove(); f.update(f.root);
  assert.equal(card.hasAttribute('data-dt-feed-hidden'), false);
  f.cleanup();
});
