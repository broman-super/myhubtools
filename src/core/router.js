// src/core/router.js - Hash-based routing (non-module)
class ReynaHubRouter {
  constructor() {
    this.currentHash = '';
    this.onNavigate = null;
    this.init();
  }

  init() {
    window.addEventListener('hashchange', () => this.handleRoute());
  }

  handleRoute() {
    var hash = window.location.hash || '';
    if (hash === this.currentHash) return;
    this.currentHash = hash;

    if (!hash || hash === '#' || hash === '#dashboard') {
      if (this.onNavigate) this.onNavigate(null);
    } else {
      var path = this.getToolPath(hash);
      if (path && this.onNavigate) {
        this.onNavigate({ hash: hash, path: path });
      }
    }
  }

  navigate(hash) {
    window.location.hash = hash;
  }

  // Kembali ke dashboard: hash dinetralkan supaya modul yang sama bisa dibuka lagi
  // (tanpa ini, navigate() ke hash yang sama tidak memicu hashchange).
  reset() {
    this.currentHash = '#dashboard';
    if (window.location.hash && window.location.hash !== '#dashboard') {
      try { window.history.replaceState(null, '', '#dashboard'); }
      catch (e) { window.location.hash = '#dashboard'; }
    }
  }

  getToolPath(hash) {
    var clean = hash.split('?')[0];
    // Share link publik: #ss-<slug> → planner (share mode; hash tool lama tak tersentuh)
    if (clean.indexOf('#ss-') === 0) return 'Productive/planner/taskschedule.html';
    var map = {
      '#productive/planner': 'Productive/planner/taskschedule.html',
      '#productive/analytic': 'Productive/analytic/Analytic.html',
      '#productive/nwb-analytics': 'Productive/nwb-analytics/index.html',
      '#productive/latch': 'Productive/latch/latch.html',
      '#productive/panduan-pengoperasian': 'Productive/panduan-pengoperasian/panduan-pengoperasian.html',
      '#productive/rnd-roadmap': 'Productive/Project_develop/dist/index.html',
      '#productive/sppd': 'Productive/ArchiveDoc/index.html',
      '#productive/meta-insight': 'Productive/meta-insight/meta-insight-dashboard.html',
      '#productive/host-live': 'Productive/host-live/index.html',
      '#utilities/outbond': 'Productive/outbound-track/outbound-track.html',
      '#utilities/activity': 'Productive/activity-tracker/tracking.html',
      '#utilities/retur': 'Productive/retur-track/retur-track.html',
      '#utilities/merger': 'Productive/pdf-merger/PDFM_V2.html',
      '#utilities/faktur': 'Productive/faktur-penjualan/Index.html',
      '#utilities/kalkulator-harga-jual': 'Productive/kalkulator-harga-jual/index.html',
      '#doc/dak': 'dak/form-dak.html',
      '#external/resi': 'Productive/resi-generator/Index.html'
    };
    return map[clean] || '';
  }
}
