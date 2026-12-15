'use strict';
const { test } = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');

const source = fs.readFileSync(path.join(__dirname, '../../src/power/dearrow.js'), 'utf8');

class Element {
  constructor(tag = 'div') {
    this.tag = tag;
    this.attributes = {};
    this.dataset = {};
    this.listeners = {};
    this.children = [];
    this.isConnected = true;
    this.textContent = '';
    this.src = '';
    this.parentElement = null;
  }
  setAttribute(k, v) { this.attributes[k] = String(v); if (k === 'src') this.src = String(v); }
  getAttribute(k) { return Object.hasOwn(this.attributes, k) ? this.attributes[k] : null; }
  hasAttribute(k) { return Object.hasOwn(this.attributes, k); }
  removeAttribute(k) { delete this.attributes[k]; }
  addEventListener(type, fn) { (this.listeners[type] ||= []).push(fn); }
  emit(type) { for (const fn of this.listeners[type] || []) fn({}); }
  matches() { return false; }
  closest() { return null; }
  querySelector() { return null; }
  querySelectorAll() { return []; }
}

test('replaces card title and thumbnail, falls back on image error, and restores on cleanup', async () => {
  const link = new Element('a');
  link.setAttribute('href', '/watch?v=abcdefghijk');
  const titleEl = new Element('span');
  titleEl.textContent = 'SHOCKING CLICKBAIT!!!';
  const img = new Element('img');
  img.setAttribute('src', 'https://i.ytimg.com/vi/abcdefghijk/hqdefault.jpg');

  const card = new Element('ytd-rich-item-renderer');
  card.matches = (sel) => sel.includes('ytd-rich-item-renderer');
  card.querySelector = (sel) => {
    if (sel.includes('a#thumbnail')) return link;
    if (sel.includes('#video-title')) return titleEl;
    if (sel.includes('img')) return img;
    return null;
  };

  const watchTitle = new Element('yt-formatted-string');
  watchTitle.textContent = 'SHOCKING CLICKBAIT!!!';

  const root = new Element('html');
  root.querySelectorAll = (sel) => sel.includes('ytd-rich-item-renderer') ? [card] : [];
  const document = {
    documentElement: root,
    querySelector: (sel) => sel.includes('ytd-watch-metadata') ? watchTitle : null,
  };

  const requests = [];
  let mount;
  let immediate = false;
  const controller = new AbortController();
  vm.runInNewContext(source, {
    DT: { register: (_name, fn) => { mount = fn; } },
    Element,
    URL,
    document,
    location: { origin: 'https://www.youtube.com', pathname: '/watch', href: 'https://www.youtube.com/watch?v=abcdefghijk' },
    setTimeout: (fn) => { immediate = true; fn(); return 1; },
    clearTimeout: () => {},
  });

  mount({
    settings: { dearrow: true },
    signal: controller.signal,
    onChange: (cb) => cb([root]),
    request: async (msg) => {
      requests.push(msg);
      return {
        ok: true,
        entries: {
          abcdefghijk: {
            title: 'Plain Informative Title',
            thumbnail: 'https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID=abcdefghijk&time=12.000',
          },
        },
      };
    },
  });

  await new Promise(setImmediate);
  assert.equal(immediate, true);
  assert.equal(requests.length, 1);
  assert.deepEqual([...requests[0].ids], ['abcdefghijk']);
  assert.equal(titleEl.textContent, 'Plain Informative Title');
  assert.equal(watchTitle.textContent, 'Plain Informative Title');
  assert.match(img.src, /dearrow-thumb\.ajay\.app/);

  img.emit('error');
  assert.equal(img.src, 'https://i.ytimg.com/vi/abcdefghijk/hqdefault.jpg');

  controller.abort();
  assert.equal(titleEl.textContent, 'SHOCKING CLICKBAIT!!!');
  assert.equal(watchTitle.textContent, 'SHOCKING CLICKBAIT!!!');
});
