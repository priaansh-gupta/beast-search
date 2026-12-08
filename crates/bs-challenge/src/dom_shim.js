(function (global) {
  "use strict";

  global.window = global;
  global.self = global;
  global.top = global;
  global.parent = global;

  let __currentUrl = "about:blank";
  let __navOutcome = null;
  let __virtualMs = 0;
  let __nextTimerId = 1;
  const __timers = new Map();
  const __cookies = new Map();
  let __historyState = null;

  function __triggerNavigation(method, targetUrl, body, contentType) {
    if (__navOutcome !== null) return;
    const resolved = __resolveUrl(targetUrl, __currentUrl);
    if (!resolved) return;
    __navOutcome = {
      method: String(method || "GET").toUpperCase(),
      url: resolved,
      body: body !== undefined && body !== null ? String(body) : null,
      contentType: contentType ? String(contentType) : null,
      cookie: __getCookieHeader() || null,
    };
  }

  function __resolveUrl(input, base) {
    const raw = __beast_url_parse(String(input), base ? String(base) : null);
    if (!raw) return null;
    try {
      return JSON.parse(raw).href;
    } catch (_) {
      return null;
    }
  }

  function __parseUrlRaw(input, base) {
    const raw = __beast_url_parse(String(input), base !== undefined && base !== null ? String(base) : null);
    if (!raw) throw new TypeError("Invalid URL: " + input);
    return JSON.parse(raw);
  }

  function __getCookieHeader() {
    const out = [];
    for (const [k, v] of __cookies.entries()) {
      out.push(k + "=" + v);
    }
    return out.join("; ");
  }

  function __setCookieString(raw) {
    const parts = String(raw).split(";");
    const first = (parts[0] || "").trim();
    const eq = first.indexOf("=");
    if (eq <= 0) return;
    const name = first.slice(0, eq).trim();
    const val = first.slice(eq + 1).trim();
    let expired = false;
    for (let i = 1; i < parts.length; i++) {
      const attr = parts[i].trim().toLowerCase();
      if (attr.startsWith("max-age=")) {
        const age = Number(attr.slice(8).trim());
        if (!Number.isNaN(age) && age <= 0) expired = true;
      }
    }
    if (expired) {
      __cookies.delete(name);
    } else {
      __cookies.set(name, val);
    }
  }

  // Encoding & Base64
  global.atob = function atob(s) {
    return __beast_atob(String(s));
  };
  global.btoa = function btoa(s) {
    return __beast_btoa(String(s));
  };

  class TextEncoder {
    get encoding() {
      return "utf-8";
    }
    encode(input = "") {
      return __beast_utf8_encode(String(input));
    }
    encodeInto(source, destination) {
      const encoded = this.encode(source);
      const written = Math.min(encoded.length, destination.length);
      for (let i = 0; i < written; i++) destination[i] = encoded[i];
      return { read: String(source).length, written };
    }
  }

  class TextDecoder {
    constructor(label = "utf-8") {
      this._encoding = String(label || "utf-8").toLowerCase();
    }
    get encoding() {
      return this._encoding;
    }
    decode(input) {
      if (input === undefined || input === null) return "";
      const bytes = __toUint8Array(input);
      return __beast_utf8_decode(bytes);
    }
  }
  global.TextEncoder = TextEncoder;
  global.TextDecoder = TextDecoder;

  function __toUint8Array(input) {
    if (input instanceof Uint8Array) return input;
    if (input instanceof ArrayBuffer) return new Uint8Array(input);
    if (ArrayBuffer.isView(input)) {
      return new Uint8Array(input.buffer, input.byteOffset, input.byteLength);
    }
    throw new TypeError("Expected ArrayBuffer or ArrayBufferView");
  }

  // URL & URLSearchParams
  class URLSearchParams {
    constructor(init = "", onChange = null) {
      this._entries = [];
      this._onChange = onChange;
      if (typeof init === "string") {
        const q = init.startsWith("?") ? init.slice(1) : init;
        if (q) {
          for (const pair of q.split("&")) {
            const idx = pair.indexOf("=");
            const k = idx >= 0 ? pair.slice(0, idx) : pair;
            const v = idx >= 0 ? pair.slice(idx + 1) : "";
            this._entries.push([
              decodeURIComponent(k.replace(/\+/g, " ")),
              decodeURIComponent(v.replace(/\+/g, " ")),
            ]);
          }
        }
      } else if (Array.isArray(init)) {
        for (const item of init) {
          this._entries.push([String(item[0]), String(item[1])]);
        }
      } else if (init && typeof init === "object") {
        if (typeof init[Symbol.iterator] === "function") {
          for (const item of init) {
            this._entries.push([String(item[0]), String(item[1])]);
          }
        } else {
          for (const k of Object.keys(init)) {
            this._entries.push([String(k), String(init[k])]);
          }
        }
      }
    }
    _notify() {
      if (this._onChange) this._onChange(this.toString());
    }
    get size() {
      return this._entries.length;
    }
    append(name, value) {
      this._entries.push([String(name), String(value)]);
      this._notify();
    }
    delete(name) {
      const key = String(name);
      this._entries = this._entries.filter(([k]) => k !== key);
      this._notify();
    }
    get(name) {
      const key = String(name);
      const hit = this._entries.find(([k]) => k === key);
      return hit ? hit[1] : null;
    }
    getAll(name) {
      const key = String(name);
      return this._entries.filter(([k]) => k === key).map(([, v]) => v);
    }
    has(name) {
      const key = String(name);
      return this._entries.some(([k]) => k === key);
    }
    set(name, value) {
      const key = String(name);
      const val = String(value);
      let replaced = false;
      const next = [];
      for (const entry of this._entries) {
        if (entry[0] === key) {
          if (!replaced) {
            next.push([key, val]);
            replaced = true;
          }
        } else {
          next.push(entry);
        }
      }
      if (!replaced) next.push([key, val]);
      this._entries = next;
      this._notify();
    }
    sort() {
      this._entries.sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0));
      this._notify();
    }
    entries() {
      return this._entries[Symbol.iterator]();
    }
    keys() {
      return this._entries.map(([k]) => k)[Symbol.iterator]();
    }
    values() {
      return this._entries.map(([, v]) => v)[Symbol.iterator]();
    }
    forEach(cb, thisArg) {
      for (const [k, v] of this._entries) cb.call(thisArg, v, k, this);
    }
    [Symbol.iterator]() {
      return this.entries();
    }
    toString() {
      return this._entries
        .map(([k, v]) => encodeURIComponent(k).replace(/%20/g, "+") + "=" + encodeURIComponent(v).replace(/%20/g, "+"))
        .join("&");
    }
  }

  class URL {
    constructor(input, base) {
      this._parts = __parseUrlRaw(input, base);
      this._searchParams = null;
    }
    get href() {
      return this._parts.href;
    }
    set href(val) {
      this._parts = __parseUrlRaw(val, undefined);
      this._searchParams = null;
    }
    get origin() { return this._parts.origin; }
    get protocol() { return this._parts.protocol; }
    get username() { return this._parts.username; }
    get password() { return this._parts.password; }
    get host() { return this._parts.host; }
    get hostname() { return this._parts.hostname; }
    get port() { return this._parts.port; }
    get pathname() { return this._parts.pathname; }
    set pathname(val) {
      const p = String(val).startsWith("/") ? String(val) : "/" + String(val);
      this._parts = __parseUrlRaw(
        this._parts.protocol + "//" + this._parts.host + p + this._parts.search + this._parts.hash
      );
    }
    get search() { return this._parts.search; }
    set search(val) {
      const s = String(val);
      const q = !s ? "" : s.startsWith("?") ? s : "?" + s;
      this._parts = __parseUrlRaw(
        this._parts.protocol + "//" + this._parts.host + this._parts.pathname + q + this._parts.hash
      );
      this._searchParams = null;
    }
    get hash() { return this._parts.hash; }
    set hash(val) {
      const h = String(val);
      const f = !h ? "" : h.startsWith("#") ? h : "#" + h;
      this._parts = __parseUrlRaw(
        this._parts.protocol + "//" + this._parts.host + this._parts.pathname + this._parts.search + f
      );
    }
    get searchParams() {
      if (!this._searchParams) {
        this._searchParams = new URLSearchParams(this._parts.search, (serialized) => {
          const q = serialized ? "?" + serialized : "";
          this._parts = __parseUrlRaw(
            this._parts.protocol + "//" + this._parts.host + this._parts.pathname + q + this._parts.hash
          );
        });
      }
      return this._searchParams;
    }
    toString() { return this.href; }
    toJSON() { return this.href; }
  }
  global.URL = URL;
  global.URLSearchParams = URLSearchParams;

  // Events
  class Event {
    constructor(type, init = {}) {
      this.type = String(type);
      this.bubbles = Boolean(init.bubbles);
      this.cancelable = Boolean(init.cancelable);
      this.defaultPrevented = false;
      this.cancelBubble = false;
      this._stopImmediate = false;
      this.target = null;
      this.currentTarget = null;
      this.isTrusted = false;
    }
    preventDefault() {
      if (this.cancelable) this.defaultPrevented = true;
    }
    stopPropagation() {
      this.cancelBubble = true;
    }
    stopImmediatePropagation() {
      this.cancelBubble = true;
      this._stopImmediate = true;
    }
    initEvent(type, bubbles = false, cancelable = false) {
      this.type = String(type);
      this.bubbles = Boolean(bubbles);
      this.cancelable = Boolean(cancelable);
    }
  }

  class CustomEvent extends Event {
    constructor(type, init = {}) {
      super(type, init);
      this.detail = init.detail !== undefined ? init.detail : null;
    }
    initCustomEvent(type, bubbles = false, cancelable = false, detail = null) {
      this.initEvent(type, bubbles, cancelable);
      this.detail = detail;
    }
  }
  global.Event = Event;
  global.CustomEvent = CustomEvent;

  class EventTarget {
    constructor() {
      this._listeners = new Map();
    }
    addEventListener(type, listener, options) {
      if (typeof listener !== "function" && (!listener || typeof listener.handleEvent !== "function")) {
        return;
      }
      const key = String(type);
      const once = Boolean(options && typeof options === "object" ? options.once : false);
      let list = this._listeners.get(key);
      if (!list) {
        list = [];
        this._listeners.set(key, list);
      }
      if (!list.some((item) => item.listener === listener)) {
        list.push({ listener, once });
      }
    }
    removeEventListener(type, listener) {
      const list = this._listeners.get(String(type));
      if (!list) return;
      const idx = list.findIndex((item) => item.listener === listener);
      if (idx >= 0) list.splice(idx, 1);
    }
    dispatchEvent(event) {
      if (!event.target) event.target = this;
      const chain = [this];
      if (event.bubbles) {
        let cur = this.parentNode || null;
        while (cur) {
          chain.push(cur);
          cur = cur.parentNode || null;
        }
        if (this !== global && chain[chain.length - 1] !== global) {
          chain.push(global);
        }
      }
      for (const target of chain) {
        event.currentTarget = target;
        const list = target._listeners ? target._listeners.get(event.type) : null;
        if (list && list.length) {
          for (const entry of [...list]) {
            if (entry.once) target.removeEventListener(event.type, entry.listener);
            if (typeof entry.listener === "function") {
              entry.listener.call(target, event);
            } else {
              entry.listener.handleEvent(event);
            }
            if (event._stopImmediate) break;
          }
        }
        const propHandler = target["on" + event.type];
        if (!event._stopImmediate && typeof propHandler === "function") {
          propHandler.call(target, event);
        }
        if (event.cancelBubble) break;
      }
      event.currentTarget = null;
      return !event.defaultPrevented;
    }
  }
  global.EventTarget = EventTarget;

  // Bind global EventTarget methods onto window
  const __windowEvents = new EventTarget();
  global.addEventListener = __windowEvents.addEventListener.bind(__windowEvents);
  global.removeEventListener = __windowEvents.removeEventListener.bind(__windowEvents);
  global.dispatchEvent = function (event) {
    if (!event.target) event.target = global;
    return __windowEvents.dispatchEvent.call(global, event);
  };
  global._listeners = __windowEvents._listeners;

  // DOM Node hierarchy
  class Node extends EventTarget {
    constructor(nodeType, nodeName) {
      super();
      this.nodeType = nodeType;
      this.nodeName = nodeName;
      this.parentNode = null;
      this.childNodes = [];
    }
    get parentElement() {
      return this.parentNode && this.parentNode.nodeType === 1 ? this.parentNode : null;
    }
    get firstChild() { return this.childNodes[0] || null; }
    get lastChild() { return this.childNodes[this.childNodes.length - 1] || null; }
    get nextSibling() {
      if (!this.parentNode) return null;
      const idx = this.parentNode.childNodes.indexOf(this);
      return idx >= 0 ? this.parentNode.childNodes[idx + 1] || null : null;
    }
    get previousSibling() {
      if (!this.parentNode) return null;
      const idx = this.parentNode.childNodes.indexOf(this);
      return idx > 0 ? this.parentNode.childNodes[idx - 1] || null : null;
    }
    appendChild(child) {
      if (child.nodeType === 11) {
        for (const c of [...child.childNodes]) this.appendChild(c);
        return child;
      }
      if (child.parentNode) child.parentNode.removeChild(child);
      child.parentNode = this;
      this.childNodes.push(child);
      return child;
    }
    insertBefore(newNode, refNode) {
      if (!refNode) return this.appendChild(newNode);
      const idx = this.childNodes.indexOf(refNode);
      if (idx < 0) return this.appendChild(newNode);
      if (newNode.parentNode) newNode.parentNode.removeChild(newNode);
      newNode.parentNode = this;
      this.childNodes.splice(idx, 0, newNode);
      return newNode;
    }
    removeChild(child) {
      const idx = this.childNodes.indexOf(child);
      if (idx >= 0) {
        this.childNodes.splice(idx, 1);
        child.parentNode = null;
      }
      return child;
    }
    replaceChild(newChild, oldChild) {
      const idx = this.childNodes.indexOf(oldChild);
      if (idx < 0) return oldChild;
      if (newChild.parentNode) newChild.parentNode.removeChild(newChild);
      newChild.parentNode = this;
      oldChild.parentNode = null;
      this.childNodes[idx] = newChild;
      return oldChild;
    }
    remove() {
      if (this.parentNode) this.parentNode.removeChild(this);
    }
    contains(other) {
      let cur = other;
      while (cur) {
        if (cur === this) return true;
        cur = cur.parentNode;
      }
      return false;
    }
    get textContent() {
      if (this.nodeType === 3 || this.nodeType === 8) return this._data || "";
      return this.childNodes.map((c) => (c.nodeType === 8 ? "" : c.textContent)).join("");
    }
    set textContent(val) {
      if (this.nodeType === 3 || this.nodeType === 8) {
        this._data = String(val);
        return;
      }
      for (const c of [...this.childNodes]) c.parentNode = null;
      this.childNodes = [];
      if (val !== null && val !== undefined && String(val) !== "") {
        this.appendChild(new Text(String(val)));
      }
    }
    cloneNode(deep = false) {
      const copy = __cloneSingle(this);
      if (deep) {
        for (const c of this.childNodes) copy.appendChild(c.cloneNode(true));
      }
      return copy;
    }
  }

  class Text extends Node {
    constructor(data = "") {
      super(3, "#text");
      this._data = String(data);
    }
    get data() { return this._data; }
    set data(v) { this._data = String(v); }
    get nodeValue() { return this._data; }
    set nodeValue(v) { this._data = String(v); }
  }

  class Comment extends Node {
    constructor(data = "") {
      super(8, "#comment");
      this._data = String(data);
    }
    get data() { return this._data; }
    set data(v) { this._data = String(v); }
  }

  class DocumentFragment extends Node {
    constructor() {
      super(11, "#document-fragment");
    }
    get children() {
      return this.childNodes.filter((c) => c.nodeType === 1);
    }
  }

  class Element extends Node {
    constructor(tagName) {
      const lower = String(tagName).toLowerCase();
      super(1, lower.toUpperCase());
      this._tag = lower;
      this._attrs = new Map();
      this.style = {};
    }
    get tagName() { return this.nodeName; }
    get children() { return this.childNodes.filter((c) => c.nodeType === 1); }
    get firstElementChild() { return this.children[0] || null; }
    get lastElementChild() { const ch = this.children; return ch[ch.length - 1] || null; }
    getAttribute(name) {
      const k = String(name).toLowerCase();
      return this._attrs.has(k) ? this._attrs.get(k) : null;
    }
    setAttribute(name, value) {
      this._attrs.set(String(name).toLowerCase(), String(value));
    }
    removeAttribute(name) {
      this._attrs.delete(String(name).toLowerCase());
    }
    hasAttribute(name) {
      return this._attrs.has(String(name).toLowerCase());
    }
    get id() { return this.getAttribute("id") || ""; }
    set id(v) { this.setAttribute("id", v); }
    get className() { return this.getAttribute("class") || ""; }
    set className(v) { this.setAttribute("class", v); }
    get classList() {
      const el = this;
      return {
        contains: (c) => __splitWs(el.className).includes(String(c)),
        add: (...cls) => {
          const cur = new Set(__splitWs(el.className));
          for (const c of cls) cur.add(String(c));
          el.className = [...cur].join(" ");
        },
        remove: (...cls) => {
          const rem = new Set(cls.map(String));
          el.className = __splitWs(el.className).filter((c) => !rem.has(c)).join(" ");
        },
        toggle: (c, force) => {
          const key = String(c);
          const items = __splitWs(el.className);
          const has = items.includes(key);
          const next = force !== undefined ? Boolean(force) : !has;
          if (next) {
            if (!has) {
              items.push(key);
              el.className = items.join(" ");
            }
          } else {
            el.className = items.filter((x) => x !== key).join(" ");
          }
          return next;
        },
      };
    }
    get dataset() {
      const el = this;
      return new Proxy({}, {
        get(_, prop) {
          if (typeof prop !== "string") return undefined;
          const attr = "data-" + prop.replace(/[A-Z]/g, (m) => "-" + m.toLowerCase());
          const v = el.getAttribute(attr);
          return v === null ? undefined : v;
        },
        set(_, prop, val) {
          const attr = "data-" + String(prop).replace(/[A-Z]/g, (m) => "-" + m.toLowerCase());
          el.setAttribute(attr, val);
          return true;
        },
      });
    }
    get innerText() { return this.textContent; }
    set innerText(v) { this.textContent = v; }
    get innerHTML() {
      return this.childNodes.map(__serializeNode).join("");
    }
    set innerHTML(v) {
      this.textContent = String(v);
    }
    get outerHTML() { return __serializeNode(this); }
    get href() {
      const raw = this.getAttribute("href");
      return raw === null ? "" : (__resolveUrl(raw, __currentUrl) || raw);
    }
    set href(v) { this.setAttribute("href", v); }
    get src() {
      const raw = this.getAttribute("src");
      return raw === null ? "" : (__resolveUrl(raw, __currentUrl) || raw);
    }
    set src(v) { this.setAttribute("src", v); }
    get name() { return this.getAttribute("name") || ""; }
    set name(v) { this.setAttribute("name", v); }
    get type() { return (this.getAttribute("type") || "").toLowerCase(); }
    set type(v) { this.setAttribute("type", v); }
    get disabled() { return this.hasAttribute("disabled"); }
    set disabled(v) { if (v) this.setAttribute("disabled", ""); else this.removeAttribute("disabled"); }
    querySelector(sel) { return __querySelectorAll(this, sel)[0] || null; }
    querySelectorAll(sel) { return __querySelectorAll(this, sel); }
    getElementsByTagName(tag) {
      const target = String(tag).toLowerCase();
      return __walkElements(this, (el) => target === "*" || el._tag === target);
    }
    getElementsByClassName(names) {
      const req = __splitWs(names);
      if (!req.length) return [];
      return __walkElements(this, (el) => {
        const cls = __splitWs(el.className);
        return req.every((c) => cls.includes(c));
      });
    }
  }

  class HTMLElement extends Element {}

  class HTMLInputElement extends HTMLElement {
    constructor(tag = "input") {
      super(tag);
      this._value = null;
      this._checked = null;
    }
    get value() {
      if (this._value !== null) return this._value;
      return this.getAttribute("value") || "";
    }
    set value(v) { this._value = String(v); }
    get checked() {
      if (this._checked !== null) return this._checked;
      return this.hasAttribute("checked");
    }
    set checked(v) { this._checked = Boolean(v); }
    get type() { return (this.getAttribute("type") || "text").toLowerCase(); }
    set type(v) { this.setAttribute("type", v); }
  }

  class HTMLCanvasElement extends HTMLElement {
    get width() { return Number(this.getAttribute("width")) || 300; }
    set width(v) { this.setAttribute("width", String(v)); }
    get height() { return Number(this.getAttribute("height")) || 150; }
    set height(v) { this.setAttribute("height", String(v)); }
    getContext() {
      const noop = () => {};
      return {
        canvas: this,
        fillStyle: "#000",
        strokeStyle: "#000",
        font: "10px sans-serif",
        fillRect: noop,
        clearRect: noop,
        strokeRect: noop,
        fillText: noop,
        strokeText: noop,
        beginPath: noop,
        closePath: noop,
        moveTo: noop,
        lineTo: noop,
        arc: noop,
        fill: noop,
        stroke: noop,
        save: noop,
        restore: noop,
        measureText: (t) => ({ width: String(t || "").length * 6 }),
        getImageData: (_x, _y, w, h) => ({ data: new Uint8ClampedArray((w || 1) * (h || 1) * 4), width: w || 1, height: h || 1 }),
        putImageData: noop,
        getParameter: () => "",
        getExtension: () => null,
      };
    }
    toDataURL() { return "data:image/png;base64,"; }
  }

  const FORM_CONTROLS = new Set(["input", "select", "textarea", "button", "fieldset"]);

  class HTMLFormElement extends HTMLElement {
    constructor() {
      super("form");
    }
    get method() {
      const raw = (this.getAttribute("method") || "").trim().toLowerCase();
      return raw === "post" || raw === "dialog" ? raw : "get";
    }
    set method(v) { this.setAttribute("method", v); }
    get action() {
      const raw = this.getAttribute("action");
      if (!raw) return __currentUrl;
      return __resolveUrl(raw, __currentUrl) || raw;
    }
    set action(v) { this.setAttribute("action", v); }
    get enctype() {
      const raw = (this.getAttribute("enctype") || "").trim().toLowerCase();
      if (raw === "multipart/form-data" || raw === "text/plain") return raw;
      return "application/x-www-form-urlencoded";
    }
    set enctype(v) { this.setAttribute("enctype", v); }
    get elements() {
      const form = this;
      const getControls = () => {
        const list = __walkElements(form, (el) => FORM_CONTROLS.has(el._tag));
        const formId = form.id;
        if (formId) {
          for (const el of __walkElements(document.documentElement, (n) => FORM_CONTROLS.has(n._tag))) {
            if (el.getAttribute("form") === formId && !list.includes(el)) {
              list.push(el);
            }
          }
        }
        return list;
      };
      const base = {
        namedItem(name) {
          const key = String(name);
          return getControls().find((el) => el.name === key || el.id === key) || null;
        },
        item(idx) {
          return getControls()[idx] || null;
        },
        [Symbol.iterator]() {
          return getControls()[Symbol.iterator]();
        },
      };
      return new Proxy(base, {
        get(target, prop) {
          if (prop === "length") return getControls().length;
          if (prop in target) return target[prop];
          if (typeof prop === "string" && /^\d+$/.test(prop)) {
            return getControls()[Number(prop)];
          }
          if (typeof prop === "string") {
            return target.namedItem(prop) || undefined;
          }
          return undefined;
        },
      });
    }
    _submitInternal(submitter) {
      const method = this.method;
      if (method === "dialog") return;
      const actionUrl = (submitter && submitter.getAttribute("formaction"))
        ? (__resolveUrl(submitter.getAttribute("formaction"), __currentUrl) || this.action)
        : this.action;
      const pairs = [];
      for (const el of this.elements) {
        if (el.disabled || !el.name) continue;
        if (el._tag === "input") {
          const t = el.type;
          if ((t === "checkbox" || t === "radio") && !el.checked) continue;
          if ((t === "submit" || t === "button" || t === "reset" || t === "image") && el !== submitter) continue;
        } else if (el._tag === "button" && el !== submitter) {
          continue;
        }
        pairs.push([el.name, el.value || ""]);
      }
      const params = new URLSearchParams(pairs);
      if (method === "post") {
        // Browsers normalize multipart text fields to urlencoded on form submission.
        __triggerNavigation("POST", actionUrl, params.toString(), "application/x-www-form-urlencoded");
      } else {
        const u = new URL(actionUrl);
        u.search = params.toString();
        __triggerNavigation("GET", u.href, null, null);
      }
    }
    submit() {
      this._submitInternal(null);
    }
    requestSubmit(submitter = null) {
      const ev = new Event("submit", { bubbles: true, cancelable: true });
      if (this.dispatchEvent(ev)) {
        this._submitInternal(submitter);
      }
    }
  }

  global.Node = Node;
  global.Element = Element;
  global.HTMLElement = HTMLElement;
  global.HTMLFormElement = HTMLFormElement;
  global.HTMLInputElement = HTMLInputElement;
  global.HTMLCanvasElement = HTMLCanvasElement;

  function __createElementForTag(tagName) {
    const lower = String(tagName).toLowerCase();
    if (lower === "form") return new HTMLFormElement();
    if (lower === "input" || lower === "textarea" || lower === "select" || lower === "button") {
      return new HTMLInputElement(lower);
    }
    if (lower === "canvas") return new HTMLCanvasElement("canvas");
    return new HTMLElement(lower);
  }

  function __cloneSingle(node) {
    if (node.nodeType === 3) return new Text(node._data);
    if (node.nodeType === 8) return new Comment(node._data);
    if (node.nodeType === 11) return new DocumentFragment();
    const copy = __createElementForTag(node._tag);
    for (const [k, v] of node._attrs.entries()) copy._attrs.set(k, v);
    if (node._value !== undefined) copy._value = node._value;
    if (node._checked !== undefined) copy._checked = node._checked;
    return copy;
  }

  function __serializeNode(node) {
    if (node.nodeType === 3) return node._data;
    if (node.nodeType === 8) return "<!--" + node._data + "-->";
    if (node.nodeType !== 1) return "";
    let attrs = "";
    for (const [k, v] of node._attrs.entries()) {
      attrs += " " + k + '="' + String(v).replace(/"/g, "&quot;") + '"';
    }
    return "<" + node._tag + attrs + ">" + node.childNodes.map(__serializeNode).join("") + "</" + node._tag + ">";
  }

  function __splitWs(raw) {
    const s = String(raw || "");
    const out = [];
    let start = -1;
    for (let i = 0; i < s.length; i++) {
      const code = s.charCodeAt(i);
      const isWs = code === 32 || code === 9 || code === 10 || code === 13 || code === 12;
      if (isWs) {
        if (start >= 0) {
          out.push(s.slice(start, i));
          start = -1;
        }
      } else if (start < 0) {
        start = i;
      }
    }
    if (start >= 0) out.push(s.slice(start));
    return out;
  }

  function __walkElements(root, predicate) {
    const out = [];
    if (!root) return out;
    const stack = [];
    for (let i = root.childNodes.length - 1; i >= 0; i--) {
      if (root.childNodes[i].nodeType === 1) stack.push(root.childNodes[i]);
    }
    while (stack.length > 0) {
      const el = stack.pop();
      if (predicate(el)) out.push(el);
      for (let i = el.childNodes.length - 1; i >= 0; i--) {
        if (el.childNodes[i].nodeType === 1) stack.push(el.childNodes[i]);
      }
    }
    return out;
  }

  // Lightweight CSS selector engine (comma, descendant, child, tag#id.class[attr])
  function __matchesSimple(el, simple) {
    if (!simple || el.nodeType !== 1) return false;
    let rest = simple.trim();
    if (!rest) return false;
    if (rest === "*") return true;
    const tagMatch = rest.match(/^[a-zA-Z0-9_-]+/);
    if (tagMatch) {
      if (el._tag !== tagMatch[0].toLowerCase()) return false;
      rest = rest.slice(tagMatch[0].length);
    } else if (rest.startsWith("*")) {
      rest = rest.slice(1);
    }
    while (rest.length > 0) {
      if (rest[0] === "#") {
        const m = rest.match(/^#([a-zA-Z0-9_:-]+)/);
        if (!m || el.id !== m[1]) return false;
        rest = rest.slice(m[0].length);
      } else if (rest[0] === ".") {
        const m = rest.match(/^\.([a-zA-Z0-9_:-]+)/);
        if (!m || !el.classList.contains(m[1])) return false;
        rest = rest.slice(m[0].length);
      } else if (rest[0] === "[") {
        const m = rest.match(/^\[([^\s\]=~|^$*]+)(?:\s*([~|^$*]?=)\s*(?:"([^"]*)"|'([^']*)'|([^\]]*)))?\]/);
        if (!m) return false;
        const attrName = m[1].toLowerCase();
        const op = m[2];
        const expected = m[3] !== undefined ? m[3] : m[4] !== undefined ? m[4] : (m[5] || "").trim();
        const actual = el.getAttribute(attrName);
        if (actual === null) return false;
        if (op === "=" && actual !== expected) return false;
        if (op === "^=" && !actual.startsWith(expected)) return false;
        if (op === "$=" && !actual.endsWith(expected)) return false;
        if (op === "*=" && !actual.includes(expected)) return false;
        if (op === "|=" && actual !== expected && !actual.startsWith(expected + "-")) return false;
        if (op === "~=" && !__splitWs(actual).includes(expected)) return false;
        rest = rest.slice(m[0].length);
      } else {
        return false;
      }
    }
    return true;
  }

  function __matchesSelector(el, selector) {
    const tokens = __splitWs(String(selector).replace(/>/g, " > "));
    if (!tokens.length) return false;
    if (!__matchesSimple(el, tokens[tokens.length - 1])) return false;
    let cur = el;
    for (let i = tokens.length - 2; i >= 0; i--) {
      if (tokens[i] === ">") {
        i--;
        cur = cur.parentElement;
        if (!cur || !__matchesSimple(cur, tokens[i])) return false;
      } else {
        let p = cur.parentElement;
        while (p && !__matchesSimple(p, tokens[i])) p = p.parentElement;
        if (!p) return false;
        cur = p;
      }
    }
    return true;
  }

  function __querySelectorAll(root, selector) {
    const groups = String(selector).split(",").map((s) => s.trim()).filter(Boolean);
    if (!groups.length) return [];
    return __walkElements(root, (el) => groups.some((g) => __matchesSelector(el, g)));
  }

  // Location & History
  const __locationObj = {
    get href() { return __currentUrl; },
    set href(v) { __triggerNavigation("GET", v, null, null); },
    get origin() { return new URL(__currentUrl).origin; },
    get protocol() { return new URL(__currentUrl).protocol; },
    get host() { return new URL(__currentUrl).host; },
    get hostname() { return new URL(__currentUrl).hostname; },
    get port() { return new URL(__currentUrl).port; },
    get pathname() { return new URL(__currentUrl).pathname; },
    set pathname(v) {
      const u = new URL(__currentUrl);
      u.pathname = v;
      __triggerNavigation("GET", u.href, null, null);
    },
    get search() { return new URL(__currentUrl).search; },
    set search(v) {
      const u = new URL(__currentUrl);
      u.search = v;
      __triggerNavigation("GET", u.href, null, null);
    },
    get hash() { return new URL(__currentUrl).hash; },
    assign(v) { __triggerNavigation("GET", v, null, null); },
    replace(v) { __triggerNavigation("GET", v, null, null); },
    reload() { __triggerNavigation("GET", __currentUrl, null, null); },
    toString() { return __currentUrl; },
  };

  Object.defineProperty(global, "location", {
    configurable: false,
    enumerable: true,
    get() { return __locationObj; },
    set(v) { __triggerNavigation("GET", v, null, null); },
  });

  global.history = {
    get state() { return __historyState; },
    get length() { return 1; },
    pushState(state, _title, url) {
      __historyState = state !== undefined ? state : null;
      if (url !== undefined && url !== null) {
        const resolved = __resolveUrl(url, __currentUrl);
        if (resolved) __currentUrl = resolved;
      }
    },
    replaceState(state, _title, url) {
      __historyState = state !== undefined ? state : null;
      if (url !== undefined && url !== null) {
        const resolved = __resolveUrl(url, __currentUrl);
        if (resolved) __currentUrl = resolved;
      }
    },
    back() {},
    forward() {},
    go() {},
  };

  // Document
  class Document extends Node {
    constructor() {
      super(9, "#document");
      this.documentElement = new HTMLElement("html");
      this.head = new HTMLElement("head");
      this.body = new HTMLElement("body");
      this.documentElement.appendChild(this.head);
      this.documentElement.appendChild(this.body);
      this.childNodes.push(this.documentElement);
      this.documentElement.parentNode = this;
      this.readyState = "loading";
      this.visibilityState = "visible";
      this.hidden = false;
      this.referrer = "";
    }
    get location() { return __locationObj; }
    set location(v) { __triggerNavigation("GET", v, null, null); }
    get URL() { return __currentUrl; }
    get documentURI() { return __currentUrl; }
    get domain() { return new URL(__currentUrl).hostname; }
    get cookie() { return __getCookieHeader(); }
    set cookie(v) { __setCookieString(v); }
    get forms() { return this.getElementsByTagName("form"); }
    get title() {
      const t = this.getElementsByTagName("title")[0];
      return t ? t.textContent : "";
    }
    set title(v) {
      let t = this.getElementsByTagName("title")[0];
      if (!t) {
        t = this.createElement("title");
        if (this.head) this.head.appendChild(t);
      }
      t.textContent = String(v);
    }
    createElement(tag) { return __createElementForTag(tag); }
    createTextNode(text) { return new Text(text); }
    createComment(text) { return new Comment(text); }
    createDocumentFragment() { return new DocumentFragment(); }
    createEvent(iface) {
      const kind = String(iface || "").toLowerCase();
      return kind.includes("custom") ? new CustomEvent("") : new Event("");
    }
    getElementById(id) {
      const target = String(id);
      return __walkElements(this, (el) => el.id === target)[0] || null;
    }
    querySelector(sel) { return __querySelectorAll(this, sel)[0] || null; }
    querySelectorAll(sel) { return __querySelectorAll(this, sel); }
    getElementsByTagName(tag) {
      const target = String(tag).toLowerCase();
      return __walkElements(this, (el) => target === "*" || el._tag === target);
    }
    getElementsByClassName(names) {
      return this.documentElement.getElementsByClassName(names);
    }
    write() {}
  }

  const __doc = new Document();
  global.Document = Document;
  global.document = __doc;

  // Navigator & WebCrypto
  const __navigator = {
    userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15",
    language: "en-US",
    languages: ["en-US", "en"],
    platform: "MacIntel",
    hardwareConcurrency: 4,
    cookieEnabled: true,
    webdriver: false,
    sendBeacon() { return false; },
  };
  global.navigator = __navigator;

  global.crypto = {
    getRandomValues(typedArray) {
      if (!ArrayBuffer.isView(typedArray)) {
        throw new TypeError("Expected TypedArray");
      }
      let elemBytes = 1;
      let signed = false;
      if (typedArray instanceof Int8Array) { elemBytes = 1; signed = true; }
      else if (typedArray instanceof Uint8Array || typedArray instanceof Uint8ClampedArray) { elemBytes = 1; signed = false; }
      else if (typedArray instanceof Int16Array) { elemBytes = 2; signed = true; }
      else if (typedArray instanceof Uint16Array) { elemBytes = 2; signed = false; }
      else if (typedArray instanceof Int32Array) { elemBytes = 4; signed = true; }
      else if (typedArray instanceof Uint32Array) { elemBytes = 4; signed = false; }
      else {
        throw new TypeError("Unsupported TypedArray for getRandomValues");
      }
      __beast_get_random_values(typedArray, elemBytes, signed);
      return typedArray;
    },
    randomUUID() {
      const b = new Uint8Array(16);
      this.getRandomValues(b);
      b[6] = (b[6] & 0x0f) | 0x40;
      b[8] = (b[8] & 0x3f) | 0x80;
      const hex = Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
      return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
    },
    subtle: {
      async digest(algorithm, data) {
        const alg = typeof algorithm === "string" ? algorithm : (algorithm && algorithm.name) || "";
        const bytes = __toUint8Array(data);
        const len = bytes.length;
        if (len <= 4096) {
          let ascii = true;
          for (let i = 0; i < len; i++) {
            if (bytes[i] >= 128) { ascii = false; break; }
          }
          if (ascii) {
            return __beast_digest_ascii(String(alg), String.fromCharCode.apply(null, bytes));
          }
        }
        return __beast_digest(String(alg), bytes);
      },
    },
  };

  // Timers & Performance
  const __timeOrigin = Date.now();
  global.performance = {
    timeOrigin: __timeOrigin,
    timing: {
      navigationStart: __timeOrigin,
      responseStart: __timeOrigin + 1,
      domInteractive: __timeOrigin + 2,
      domContentLoadedEventStart: __timeOrigin + 3,
      loadEventStart: __timeOrigin + 4,
    },
    now() {
      return __beast_now_ms() + __virtualMs;
    },
    mark() {},
    measure() {},
  };

  function __makeStorage() {
    const map = new Map();
    return {
      get length() { return map.size; },
      key(i) { return Array.from(map.keys())[Number(i)] ?? null; },
      getItem(k) { const key = String(k); return map.has(key) ? map.get(key) : null; },
      setItem(k, v) { map.set(String(k), String(v)); },
      removeItem(k) { map.delete(String(k)); },
      clear() { map.clear(); },
    };
  }
  global.localStorage = __makeStorage();
  global.sessionStorage = __makeStorage();

  global.Image = function Image(width, height) {
    const img = __createElementForTag("img");
    if (width !== undefined) img.width = width;
    if (height !== undefined) img.height = height;
    return img;
  };

  function __scheduleTimer(fn, delay, interval, args) {
    if (typeof fn !== "function") return 0;
    const ms = Math.max(0, Number(delay) || 0);
    const id = __nextTimerId++;
    __timers.set(id, {
      id,
      fn,
      args,
      interval,
      intervalMs: Math.max(1, ms),
      fireAt: __virtualMs + ms,
    });
    return id;
  }

  global.setTimeout = (fn, delay = 0, ...args) => __scheduleTimer(fn, delay, false, args);
  global.clearTimeout = (id) => { __timers.delete(Number(id)); };
  global.setInterval = (fn, delay = 0, ...args) => __scheduleTimer(fn, delay, true, args);
  global.clearInterval = (id) => { __timers.delete(Number(id)); };
  global.queueMicrotask = (fn) => { Promise.resolve().then(fn); };
  global.requestAnimationFrame = (fn) => global.setTimeout(() => fn(global.performance.now()), 16);
  global.cancelAnimationFrame = (id) => global.clearTimeout(id);

  // Stubs: fetch, XMLHttpRequest, matchMedia, Intl, console, screen
  global.fetch = function fetch() {
    return Promise.reject(Object.assign(new Error("Network access disabled in sandbox"), { name: "NotCapable" }));
  };

  global.XMLHttpRequest = class XMLHttpRequest extends EventTarget {
    constructor() {
      super();
      this.readyState = 0;
      this.status = 0;
      this.responseText = "";
      this.response = "";
    }
    open() { this.readyState = 1; }
    setRequestHeader() {}
    send() {
      this.readyState = 4;
      this.status = 0;
      this.dispatchEvent(new Event("error"));
    }
    abort() { this.readyState = 0; }
  };

  global.matchMedia = (query) => ({
    matches: false,
    media: String(query || ""),
    onchange: null,
    addListener() {},
    removeListener() {},
    addEventListener() {},
    removeEventListener() {},
    dispatchEvent() { return false; },
  });

  global.Intl = {
    DateTimeFormat: function DateTimeFormat() {
      return {
        resolvedOptions: () => ({ locale: "en-US", timeZone: "UTC", calendar: "gregory", numberingSystem: "latn" }),
        format: (d) => new Date(d || Date.now()).toString(),
        formatToParts: () => [],
      };
    },
    NumberFormat: function NumberFormat() {
      return {
        resolvedOptions: () => ({ locale: "en-US", numberingSystem: "latn" }),
        format: (n) => String(n),
      };
    },
    Collator: function Collator() {
      return {
        compare: (a, b) => (a < b ? -1 : a > b ? 1 : 0),
        resolvedOptions: () => ({ locale: "en-US" }),
      };
    },
    PluralRules: function PluralRules() {
      return { select: (n) => (n === 1 ? "one" : "other") };
    },
  };

  global.screen = { width: 1920, height: 1080, availWidth: 1920, availHeight: 1080, colorDepth: 24, pixelDepth: 24 };
  global.devicePixelRatio = 1;
  global.getComputedStyle = () => ({ getPropertyValue: () => "" });
  global.console = { log() {}, warn() {}, error() {}, info() {}, debug() {} };
  global.alert = () => {};
  global.confirm = () => false;
  global.prompt = () => null;

  // Hydration & Rust bridge hooks
  function __hydrateNode(raw) {
    if (raw.kind === 3) return new Text(raw.text);
    if (raw.kind === 8) return new Comment(raw.text);
    const el = __createElementForTag(raw.tag || "div");
    for (const [k, v] of raw.attrs || []) {
      el._attrs.set(k, v);
    }
    for (const child of raw.children || []) {
      el.appendChild(__hydrateNode(child));
    }
    return el;
  }

  global.__beast_init = function (url, userAgent, domJson) {
    __currentUrl = url;
    if (userAgent) __navigator.userAgent = userAgent;
    const rootRaw = JSON.parse(domJson);
    const rootEl = __hydrateNode(rootRaw);
    __doc.childNodes = [];
    __doc.appendChild(rootEl);
    __doc.documentElement = rootEl;
    __doc.head = rootEl.querySelector("head");
    __doc.body = rootEl.querySelector("body");
    if (!__doc.head) {
      __doc.head = __doc.createElement("head");
      rootEl.insertBefore(__doc.head, rootEl.firstChild);
    }
    if (!__doc.body) {
      __doc.body = __doc.createElement("body");
      rootEl.appendChild(__doc.body);
    }
  };

  global.__beast_dispatch_dom_content_loaded = function () {
    __doc.readyState = "interactive";
    __doc.dispatchEvent(new Event("DOMContentLoaded", { bubbles: true }));
  };

  global.__beast_dispatch_load = function () {
    __doc.readyState = "complete";
    global.dispatchEvent(new Event("load", { bubbles: false }));
  };

  global.__beast_has_navigated = function () {
    return __navOutcome !== null;
  };

  global.__beast_run_next_timer = function (maxVirtualMs) {
    if (__navOutcome !== null || __timers.size === 0) return false;
    let next = null;
    for (const t of __timers.values()) {
      if (next === null || t.fireAt < next.fireAt || (t.fireAt === next.fireAt && t.id < next.id)) {
        next = t;
      }
    }
    if (!next || next.fireAt > maxVirtualMs) return false;
    __virtualMs = Math.max(__virtualMs, next.fireAt);
    if (next.interval) {
      next.fireAt = __virtualMs + next.intervalMs;
    } else {
      __timers.delete(next.id);
    }
    next.fn.apply(global, next.args);
    return true;
  };

  global.__beast_take_outcome = function () {
    return __navOutcome ? JSON.stringify(__navOutcome) : null;
  };
})(globalThis);
