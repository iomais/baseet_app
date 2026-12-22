// نافذة إزالة بسيط — نفس ستايل المثبت.
// بترفض الإزالة لو مش متثبتة، وبعد الإزالة بتعرض النتيجة وتقفل.

const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args || {});
const el = (id) => document.getElementById(id);

let keepData = true;
let busy = false;

function paintChoice() {
  el('opt-keep').classList.toggle('on', keepData);
  el('opt-wipe').classList.toggle('on', !keepData);
  el('opt-keep').setAttribute('aria-checked', keepData ? 'true' : 'false');
  el('opt-wipe').setAttribute('aria-checked', keepData ? 'false' : 'true');
  // علامات الكارت بتتبع الاختيار: ✓ = هيفضل، ✗ = هيتحذف
  document.querySelectorAll('[data-mark]').forEach((m) => {
    m.textContent = keepData ? '✓' : '✗';
    m.classList.toggle('off', !keepData);
  });
}

// اختيار الحذف النهائي بيحتاج تأكيد تاني قبل التنفيذ
function showConfirm(on) {
  el('confirm').hidden = !on;
  el('btn-remove').hidden = on;
  el('btn-cancel').hidden = on;
  el('form').classList.toggle('confirming', on);
}

function choose(keep) {
  if (busy) return;
  keepData = keep;
  paintChoice();
}

function show(id) {
  ['form', 'done', 'blocked'].forEach((k) => {
    el(k).hidden = k !== id;
  });
}

function closeWindow() {
  const w = window.__TAURI__ && window.__TAURI__.window;
  if (w && w.getCurrentWindow) w.getCurrentWindow().close();
}

function wireWindowButtons() {
  const w = window.__TAURI__ && window.__TAURI__.window;
  if (!w || !w.getCurrentWindow) return;
  const win = w.getCurrentWindow();
  el('win-close').addEventListener('click', () => win.close());
}

async function remove() {
  if (busy) return;
  // الحذف النهائي: تأكيد تاني الأول
  if (!keepData && el('confirm').hidden) {
    showConfirm(true);
    return;
  }
  busy = true;
  const btn = el('btn-remove');
  btn.disabled = true;
  el('btn-cancel').disabled = true;
  btn.textContent = 'جارٍ الإزالة…';
  try {
    await invoke('uninstall_run', { keepData });
    el('done-msg').textContent = keepData
      ? 'أُزيل البرنامج، وأُبقيت بياناتك في مكانها.'
      : 'أُزيل البرنامج، وحُذفت بياناته.';
    show('done');
  } catch (e) {
    el('blocked-msg').textContent = String(e);
    show('blocked');
  }
}

async function start() {
  paintChoice();
  el('opt-keep').addEventListener('click', () => choose(true));
  el('opt-wipe').addEventListener('click', () => choose(false));
  el('opt-keep').addEventListener('keydown', (e) => {
    if (e.key === ' ' || e.key === 'Enter') { e.preventDefault(); choose(true); }
  });
  el('opt-wipe').addEventListener('keydown', (e) => {
    if (e.key === ' ' || e.key === 'Enter') { e.preventDefault(); choose(false); }
  });
  el('btn-remove').addEventListener('click', remove);
  el('btn-confirm-wipe').addEventListener('click', remove);
  el('btn-back').addEventListener('click', () => {
    showConfirm(false);
    choose(true);
  });
  el('btn-cancel').addEventListener('click', closeWindow);
  el('btn-close-done').addEventListener('click', closeWindow);
  el('btn-close-blocked').addEventListener('click', closeWindow);
  wireWindowButtons();

  try {
    const info = await invoke('uninstaller_info');
    if (!info || !info.installed) {
      el('blocked-msg').textContent = 'الإزالة تتم من النسخة المثبَّتة فقط.';
      show('blocked');
    }
  } catch (e) {
    // لو الاستعلام نفسه فشل نكمّل بالشكل العادي، والإزالة هترفض لوحدها لو مش متثبتة
  }
}

start();
