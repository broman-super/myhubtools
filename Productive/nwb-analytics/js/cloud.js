/* NWB Cloud — penyimpanan ruang kerja di Supabase dengan password akses.
   - Password dikirim lewat HTTPS pada header x-nwb-password.
   - Edge Function nwb-api membandingkan SHA-256 password dengan hash di tabel nwb_api_keys.
   - Password diingat di localStorage browser ini setelah berhasil dibuka. */
(function () {
  'use strict';
  const cfg = window.NWB_SUPABASE || {};
  const LS_P = 'nwb.cloud.pw';
  const mem = { p: '' };

  function configured() {
    return !!(cfg.url && cfg.key && cfg.functionUrl && window.fetch);
  }

  function storeP(value) {
    mem.p = value;
    try { localStorage.setItem(LS_P, value); } catch (e) { /* mode privat: cukup memori */ }
  }
  function readP() {
    let v = '';
    try { v = localStorage.getItem(LS_P) || ''; } catch (e) { /* abaikan */ }
    return v || mem.p;
  }
  function setPassword(password) {
    const p = String(password || '').trim();
    if (!p) return;
    storeP(p);
    try { localStorage.removeItem('nwb.cloud.t'); localStorage.removeItem('nwb.cloud.k'); } catch (e) { /* abaikan */ }
  }
  function clearPassword() {
    mem.p = '';
    try { localStorage.removeItem(LS_P); } catch (e) { /* abaikan */ }
  }
  function hasPassword() { return !!readP(); }

  function validWorkspace(d) {
    return !!(d && d.version === 2 && Array.isArray(d.orders) &&
      d.orders.every(o => o && typeof o.key === 'string' && typeof o.id === 'string' && o.created && o.created.day && Array.isArray(o.items) && Number.isFinite(o.amount)) &&
      new Set(d.orders.map(x => x.key)).size === d.orders.length &&
      d.config && d.config.hpp && d.config.mapping);
  }

  async function request(method, body) {
    const password = readP();
    if (!password) throw new Error('missing-password');
    const url = cfg.functionUrl.replace(/\/$/, '') + '/nwb-api';
    const headers = {
      apikey: cfg.key,
      Authorization: 'Bearer ' + cfg.key,
      'x-nwb-password': password
    };
    if (body !== undefined) headers['Content-Type'] = 'application/json';
    let res, data = null;
    const ctrl = new AbortController();
    const timer = setTimeout(() => ctrl.abort(), 25000);
    try {
      try {
        res = await fetch(url, { method, headers, body: body !== undefined ? JSON.stringify(body) : undefined, signal: ctrl.signal });
      } catch (e) {
        throw new Error(e && e.name === 'AbortError' ? 'Server tidak merespons dalam 25 detik. Periksa koneksi lalu coba lagi.' : 'Tidak dapat menghubungi server. Periksa koneksi internet.');
      }
      try {
        data = await res.json();
      } catch (e) {
        if (e && e.name === 'AbortError') throw new Error('Server tidak merespons dalam 25 detik. Periksa koneksi lalu coba lagi.');
      }
    } finally { clearTimeout(timer); }
    if (!res.ok || !data || data.ok === false) {
      if (res.status === 401 || res.status === 403) {
        const err = new Error('Password salah. Periksa kembali lalu coba lagi.');
        err.code = 'auth';
        throw err;
      }
      if (res.status === 413) throw new Error('Data terlalu besar untuk disimpan.');
      throw new Error((data && data.error) || (res.ok ? 'Respons server tidak valid (HTTP ' + res.status + ').' : 'Server mengembalikan kode ' + res.status));
    }
    return data;
  }

  async function loadWorkspace() {
    if (!hasPassword()) throw new Error('missing-password');
    const data = await request('GET');
    if (!validWorkspace(data.workspace)) throw new Error('Isi ruang kerja tidak sesuai format V2');
    return { workspace: data.workspace, updated_at: data.updated_at, bytes: data.bytes };
  }

  async function saveWorkspace(workspace) {
    if (!hasPassword()) throw new Error('missing-password');
    return await request('PUT', { workspace });
  }

  window.NWBCloud = { configured, hasPassword, setPassword, clearPassword, loadWorkspace, saveWorkspace, validWorkspace };
})();
