const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');

const source = fs.readFileSync(path.join(__dirname, '../../src/power/feed.js'), 'utf8');

class Element {
  constructor(tag) { this.tag = tag; this.children = []; this.attributes = new Map(); this.style = {}; this.parentElement = null; }
  get isConnected() { return this.tag === 'html' || !!this.parentElement?.isConnected; }
  append(child) { child.parentElement = this; this.children.push(child); }
  prepend(child) { child.parentElement = this; this.children.unshift(child); }
  remove() { if (this.parentElement) this.parentElement.children = this.parentElement.children.filter((item) => item !== this); this.parentElement = null; }
  setAttribute(name, value) { this.attributes.set(name, value); }
  getAttribute(name) { return this.attributes.has(name) ? this.attributes.get(name) : null; }
  hasAttribute(name) { return this.attributes.has(name); }
  removeAttribute(name) { this.attributes.delete(name); }
  matches(selector) { return selector.split(',').some((part) => part.trim() === this.tag); }
  closest(selector) { return this.matches(selector) ? this : this.parentElement?.closest(selector); }
  querySelectorAll(selector) { return this.children.flatMap((child) => [...(child.matches(selector) ? [child] : []), ...child.querySelectorAll(selector)]); }
  querySelector(selector) {
    if (selector.includes('resume-playback')) return this.progress || null;
    if (selector.includes('/shorts')) return this.short ? {} : null;
    if (selector.includes('bottom-panel')) return this.badge || null;
    return this.querySelectorAll(selector)[0] || null;
  }
}

function fixture(settings, pathname = '/') {
  const root = new Element('html');
  const primary = new Element('primary');
  if (pathname === '/results') root.append(primary);
  const document = { documentElement: root, createElement: (tag) => new Element(tag), querySelector: () => pathname === '/results' ? primary : null };
  const signal = new AbortController();
  let mount, changed;
  vm.runInNewContext(source, { DT: { register(_name, fn) { mount = fn; } }, document, location: { pathname, search: '?search_query=music&sp=old' }, Element, URLSearchParams });
  const context = { settings, signal: signal.signal, onChange(fn) { changed = fn; fn([root]); } };
  const cleanup = mount(context);
  return { root, changed: (node) => changed([node]), cleanup, signal };
}

function progress(width) {
  return { style: { width }, getAttribute() { return null; } };
}

test('reused video rows recalculate watched progress and cleanup restores them', () => {
  const f = fixture({ hideWatched: true, watchedThreshold: 80 });
  const card = new Element('ytd-video-renderer');
  card.progress = progress('85%');
  f.root.append(card); f.changed(card);
  assert.equal(card.hasAttribute('data-dt-feed-hidden'), true);
  card.progress = progress('20%'); f.changed(card);
  assert.equal(card.hasAttribute('data-dt-feed-hidden'), false);
  card.progress = progress('90%'); f.changed(card);
  f.cleanup();
  assert.equal(card.hasAttribute('data-dt-feed-hidden'), false);
});

test('clean search hides discovery shelves without hiding organic results or generic sections', () => {
  const f = fixture({ cleanSearch: true }, '/results');
  const shelf = new Element('ytd-shelf-renderer');
  shelf.append(new Element('ytd-video-renderer'));
  const shortsShelf = new Element('ytd-reel-shelf-renderer');
  const section = new Element('ytd-rich-section-renderer');
  const short = new Element('ytd-video-renderer'); short.short = true;
  const video = new Element('ytd-video-renderer');
  section.append(video);
  f.root.append(shelf); f.root.append(shortsShelf); f.root.append(section); f.root.append(short); f.changed(f.root);
  assert.equal(shelf.hasAttribute('data-dt-feed-hidden'), true);
  assert.equal(shortsShelf.hasAttribute('data-dt-feed-hidden'), true);
  assert.equal(section.hasAttribute('data-dt-feed-hidden'), false);
  assert.equal(short.hasAttribute('data-dt-feed-hidden'), true);
  assert.equal(video.hasAttribute('data-dt-feed-hidden'), false);
  const link = f.root.children.find((child) => child.tag === 'primary').children[0];
  assert.equal(link.textContent, 'Newest videos');
  assert.equal(new URL(link.href, 'https://www.youtube.com').searchParams.get('sp'), 'CAISAhAB');
  f.cleanup();
});

test('mutation inside a reused card re-evaluates its ancestor', () => {
  const f = fixture({ hideShorts: true });
  const card = new Element('ytd-rich-item-renderer');
  const thumbnail = new Element('thumbnail');
  card.append(thumbnail); f.root.append(card); f.changed(card);
  card.short = true; f.changed(thumbnail);
  assert.equal(card.hasAttribute('data-dt-feed-hidden'), true);
  card.short = false; f.changed(thumbnail);
  assert.equal(card.hasAttribute('data-dt-feed-hidden'), false);
  f.signal.abort();
});
