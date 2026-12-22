// بسيط — سحب النوافذ من عنوانها.
// مفيش أي مقبض ولا نقط ولا أيقونة زيادة: اللي بيتسحب هو العنوان نفسه زي ما هو.
// بيستخدم في نافذة الإعدادات ونافذة كلمة المرور وبطاقة الدخول بس.

const WINDOW_DRAG_MARGIN = 8;

function makeWindowDraggable(box, handle) {
  const grip = handle || box.querySelector('h2') || box;
  if (!box || !grip || grip.__dragReady) return;
  grip.__dragReady = true;
  grip.classList.add('drag-handle');

  let base = null;
  let startX = 0, startY = 0, fromX = 0, fromY = 0;
  let pos = { x: 0, y: 0 };
  let active = false;

  function clamp(x, y) {
    const m = WINDOW_DRAG_MARGIN;
    const minX = m - base.left, maxX = innerWidth - m - base.right;
    const minY = m - base.top, maxY = innerHeight - m - base.bottom;
    return {
      x: Math.max(minX, Math.min(maxX, x)),
      y: Math.max(minY, Math.min(maxY, y)),
    };
  }

  function place(x, y) {
    pos = clamp(x, y);
    box.style.transform = 'translate(' + pos.x + 'px,' + pos.y + 'px)';
  }

  grip.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    // نقيس المكان الأصلي (من غير الإزاحة) عشان الحدود تتحسب صح
    const saved = box.style.transform;
    box.style.transform = '';
    const r = box.getBoundingClientRect();
    box.style.transform = saved;
    base = { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    startX = e.clientX;
    startY = e.clientY;
    fromX = pos.x;
    fromY = pos.y;
    active = true;
    document.body.classList.add('ptr-dragging');
    try { grip.setPointerCapture(e.pointerId); } catch (_) {}
    e.preventDefault();
  });

  grip.addEventListener('pointermove', (e) => {
    if (!active) return;
    place(fromX + (e.clientX - startX), fromY + (e.clientY - startY));
  });

  function stop(e) {
    if (!active) return;
    active = false;
    document.body.classList.remove('ptr-dragging');
    try { grip.releasePointerCapture(e.pointerId); } catch (_) {}
  }
  grip.addEventListener('pointerup', stop);
  grip.addEventListener('pointercancel', stop);

  window.addEventListener('blur', () => {
    if (!active) return;
    active = false;
    document.body.classList.remove('ptr-dragging');
  });

  window.addEventListener('resize', () => {
    if (base && box.isConnected) place(pos.x, pos.y);
  });
}
