// munsif.im prototypes: theme toggle and tabs only.
(function () {
  var root = document.documentElement;
  var KEY = 'ij.theme';
  function current() {
    var t = root.dataset.theme;
    if (t === 'light' || t === 'dark') return t;
    return matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  }
  function apply(t) {
    if (t === 'system') { delete root.dataset.theme; try { localStorage.removeItem(KEY); } catch (e) {} }
    else { root.dataset.theme = t; try { localStorage.setItem(KEY, t); } catch (e) {} }
    syncButtons();
  }
  function syncButtons() {
    var saved = root.dataset.theme || 'system';
    document.querySelectorAll('[data-set-theme]').forEach(function (b) {
      b.setAttribute('aria-pressed', String(b.getAttribute('data-set-theme') === saved));
    });
  }
  document.addEventListener('click', function (e) {
    var t = e.target.closest('[data-theme-toggle]');
    if (t) { apply(current() === 'dark' ? 'light' : 'dark'); return; }
    var s = e.target.closest('[data-set-theme]');
    if (s) { apply(s.getAttribute('data-set-theme')); return; }
    var tab = e.target.closest('[data-tabs] [role="tab"]');
    if (tab) select(tab);
  });
  function select(tab) {
    var list = tab.closest('[role="tablist"]');
    list.querySelectorAll('[role="tab"]').forEach(function (t) {
      var on = t === tab;
      t.setAttribute('aria-selected', String(on));
      t.tabIndex = on ? 0 : -1;
      var panel = document.getElementById(t.getAttribute('aria-controls'));
      if (panel) panel.hidden = !on;
    });
  }
  document.addEventListener('keydown', function (e) {
    var tab = e.target.closest && e.target.closest('[data-tabs] [role="tab"]');
    if (!tab || (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft')) return;
    var tabs = Array.prototype.slice.call(tab.closest('[role="tablist"]').querySelectorAll('[role="tab"]'));
    var i = tabs.indexOf(tab) + (e.key === 'ArrowRight' ? 1 : -1);
    var next = tabs[(i + tabs.length) % tabs.length];
    select(next); next.focus();
  });
  document.querySelectorAll('[data-tabs] [role="tab"]').forEach(function (t) {
    t.tabIndex = t.getAttribute('aria-selected') === 'true' ? 0 : -1;
  });
  // Phones: scroll a wide knowledge map so the selected module is in view
  document.querySelectorAll('.kmap').forEach(function (box) {
    var sel = box.querySelector('[aria-selected="true"]');
    if (!sel || box.scrollWidth <= box.clientWidth) return;
    var r = sel.getBoundingClientRect(), b = box.getBoundingClientRect();
    box.scrollLeft = Math.max(0, r.left - b.left - b.width / 2 + r.width / 2);
  });
  syncButtons();
})();
