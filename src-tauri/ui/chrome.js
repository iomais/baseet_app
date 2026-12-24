// شريط النافذة: سحب النافذة، الدبل كليك للتكبير، حدود تغيير الحجم،
// وأزرار التصغير والتكبير والإغلاق.
//
// البرنامج بقى من غير شريط نافذة أصلي (decorations: false)، فكل ده مسؤوليتنا.
// السحب بيبدأ بعد حركة ٤ بكسل عشان الدبل كليك ما يتحولش لسحب بدل تكبير.

(function () {
  const api = window.__TAURI__ && window.__TAURI__.window;
  const win = api && api.getCurrentWindow ? api.getCurrentWindow() : null;
  if (!win) return;

  const body = document.body;

  // ---------- حالة التكبير: زر التكبير بيتحول لـ«استعادة» ----------
  async function syncMax() {
    try {
      const m = await win.isMaximized();
      body.classList.toggle('maximized', !!m);
    } catch (e) {}
  }
  if (win.onResized) {
    try { win.onResized(syncMax); } catch (e) {}
  }
  syncMax();

  function toggleMax() {
    try { win.toggleMaximize(); } catch (e) {}
  }

  // ---------- السحب ----------
  // guard: أي حاجة جواه ليها سلوكها (زر، تاب، خانة) وما بتبدأش سحب.
  function bindDrag(el, guard) {
    if (!el) return;
    let armed = false;
    let dragging = false;
    let x0 = 0;
    let y0 = 0;

    const stop = () => {
      armed = false;
      dragging = false;
      document.removeEventListener('mousemove', onMove, true);
      document.removeEventListener('mouseup', stop, true);
    };

    function onMove(e) {
      if (!armed || dragging) return;
      if (Math.abs(e.clientX - x0) < 4 && Math.abs(e.clientY - y0) < 4) return;
      dragging = true;
      try { win.startDragging(); } catch (err) {}
    }

    el.addEventListener('mousedown', (e) => {
      if (e.button !== 0) return;
      if (guard && e.target.closest && e.target.closest(guard)) return;
      armed = true;
      dragging = false;
      x0 = e.clientX;
      y0 = e.clientY;
      document.addEventListener('mousemove', onMove, true);
      document.addEventListener('mouseup', stop, true);
    });

    el.addEventListener('dblclick', (e) => {
      if (guard && e.target.closest && e.target.closest(guard)) return;
      if (dragging) return;
      toggleMax();
    });
  }

  // الشريط العلوي: أي حاجة مش زر أو تبويب = مساحة سحب
  bindDrag(document.getElementById('titlebar'),
    'button, a, input, select, textarea, label, .tab, .wbtn');

  // نافذة الدخول: البطاقة كلها بتسحب النافذة ما عدا الخانات والأزرار
  bindDrag(document.getElementById('login-screen'), 'button, a, input, select, textarea, label');

  // ---------- أزرار النافذة ----------
  const btnMin = document.getElementById('win-min');
  const btnMax = document.getElementById('win-max');
  const btnClose = document.getElementById('win-close');

  if (btnMin) {
    btnMin.addEventListener('click', () => {
      try { win.minimize(); } catch (e) {}
    });
  }
  if (btnMax) btnMax.addEventListener('click', toggleMax);
  if (btnClose) {
    btnClose.addEventListener('click', () => {
      // نفس مسار الإغلاق اللي البرنامج بيستخدمه: سؤال الحفظ والتراجع وغيره
      if (typeof window.requestClose === 'function') window.requestClose();
      else { try { win.close(); } catch (e) {} }
    });
  }

  // ---------- حدود تغيير الحجم ----------
  const DIRS = {
    n: 'North', s: 'South', e: 'East', w: 'West',
    nw: 'NorthWest', ne: 'NorthEast', sw: 'SouthWest', se: 'SouthEast',
  };
  if (win.startResizeDragging) {
    Object.keys(DIRS).forEach((k) => {
      const edge = document.createElement('div');
      edge.className = 'resize-edge re-' + k;
      edge.addEventListener('mousedown', (e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        e.stopPropagation();
        try { win.startResizeDragging(DIRS[k]); } catch (err) {}
      });
      body.appendChild(edge);
    });
  }
})();
