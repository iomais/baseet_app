// مثبت بسيط — نافذة السحب والإفلات.
// تسحب أيقونة «بسيط» على فولدر «التطبيقات»، وأول ما تفلت يبدأ التثبيت.

const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args || {});
const el = (id) => document.getElementById(id);

let busy = false;
let ghost = null;
let active = false;
// وقت آخر سحب خلص، ووقت آخر مرة اتفتحت قائمة التطبيقات — للفصل بين الضغطة والسحب
let dragEndedAt = 0;
let openedAt = 0;

function setProgress(pct) {
  const n = Math.max(0, Math.min(100, Math.round(pct || 0)));
  const fill = el('install-bar-fill');
  if (fill) fill.style.width = n + '%';
  const tag = el('install-pct');
  if (tag) tag.textContent = n + '%';
}

function overFolder(x, y) {
  const r = el('install-apps').getBoundingClientRect();
  const pad = 18;
  return x >= r.left - pad && x <= r.right + pad && y >= r.top - pad && y <= r.bottom + pad;
}

function moveGhost(x, y) {
  if (!ghost) return;
  const r = ghost.getBoundingClientRect();
  ghost.style.left = x - r.width / 2 + 'px';
  ghost.style.top = y - r.height / 2 + 'px';
}

function endDrag() {
  active = false;
  dragEndedAt = Date.now();
  if (ghost) {
    ghost.remove();
    ghost = null;
  }
  el('install-icon').classList.remove('lifted');
  el('install-apps').classList.remove('hot');
}

function wireDrag() {
  const icon = el('install-icon');
  const folder = el('install-apps');

  icon.addEventListener('pointerdown', (e) => {
    if (busy) return;
    e.preventDefault();
    active = true;
    try {
      icon.setPointerCapture(e.pointerId);
    } catch (err) {}
    ghost = icon.cloneNode(true);
    ghost.removeAttribute('id');
    ghost.className = 'install-appicon install-ghost';
    document.body.appendChild(ghost);
    moveGhost(e.clientX, e.clientY);
    icon.classList.add('lifted');
  });

  icon.addEventListener('pointermove', (e) => {
    if (!active) return;
    moveGhost(e.clientX, e.clientY);
    folder.classList.toggle('hot', overFolder(e.clientX, e.clientY));
  });

  icon.addEventListener('pointerup', (e) => {
    if (!active) return;
    const hit = overFolder(e.clientX, e.clientY);
    endDrag();
    if (hit) startInstall();
  });

  icon.addEventListener('pointercancel', () => {
    if (active) endDrag();
  });

  // طريق تاني للكيبورد
  folder.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && !busy) startInstall();
  });

  // ضغطة واحدة على المجلد بتفتح قائمة التطبيقات المثبتة. الضغطة اللي بتبدأ سحب مش
  // بتوصل للمجلد أصلًا (السحب بيبدأ من الأيقونة والـpointer capture بيحوّل أحداث
  // المؤشر لها)، والسحب اللي بيتفلت على المجلد بيثبّت ومش بيفتح.
  folder.addEventListener('click', (e) => {
    if (busy) return; // التثبيت شغال
    if (active) return; // سحب شغال دلوقتي
    if (dragEndedAt && Date.now() - dragEndedAt < 350) return; // لسه مخلص سحب/إفلات
    if (openedAt && Date.now() - openedAt < 800) return; // ضغطة مزدوجة ما تفتحش مرتين
    e.preventDefault();
    openedAt = Date.now();
    invoke('open_installed_apps').catch(() => {});
  });
}

async function startInstall() {
  if (busy) return;
  busy = true;
  ['state-same', 'state-older'].forEach((id) => {
    const s = el(id);
    if (s) s.hidden = true;
  });
  const hint = el('install-hint');
  // السطر اللي تحت الأيقونات بيفضل مكانه، بيتحوّل لسطر حالة بدل ما يختفي
  hint.classList.remove('bad');
  hint.hidden = false;
  hint.textContent = 'جارٍ التثبيت…';
  el('install-prog').hidden = false;
  el('install-done').hidden = true;
  el('install-step').textContent = '';
  setProgress(0);

  let unlisten = null;
  let poll = 0;
  try {
    const ev = window.__TAURI__ && window.__TAURI__.event;
    if (ev) {
      try {
        unlisten = await ev.listen('install-progress', (e) => {
          const p = (e && e.payload) || {};
          if (p.step) hint.textContent = p.step;
          setProgress(p.pct);
        });
      } catch (e) {
        // سماع الأحداث مش مسموح في الإعدادات: بنسأل أمر الحالة كل جزء من الثانية
        poll = setInterval(async () => {
          try {
            setProgress(await invoke('install_status'));
          } catch (err) {}
        }, 150);
      }
    }
    await invoke('install_run');
    setProgress(100);
    hint.hidden = true;
    el('install-prog').hidden = true;
    el('install-done').hidden = false;
    setTimeout(() => invoke('close_app'), 1600);
  } catch (e) {
    el('install-prog').hidden = true;
    hint.hidden = false;
    hint.classList.add('bad');
    hint.textContent = 'تعذّر التثبيت: ' + (typeof e === 'string' ? e : (e && e.message) || 'خطأ غير معروف');
    busy = false;
  } finally {
    if (unlisten) unlisten();
    if (poll) clearInterval(poll);
  }
}

// أزرار النافذة (النافذة من غير فريم ويندوز)
function wireWindowButtons() {
  const w = window.__TAURI__ && window.__TAURI__.window;
  if (!w || !w.getCurrentWindow) return;
  const win = w.getCurrentWindow();
  el('win-close').addEventListener('click', () => win.close());
}

// قبل أي حاجة: هل البرنامج متثبت؟ نفس النسخة أو أحدث = مفيش تثبيت
async function checkInstalled() {
  let d = null;
  try {
    d = await invoke('install_check');
  } catch (e) {
    return;
  }
  if (!d || !d.state || d.state === 'fresh') return;

  // التحديث بيمشي في نفس شاشة التثبيت العادية: نفس الشكل ونفس السحب والإفلات
  // لازم الخروج قبل أي إخفاء، وإلا الشاشة تفضل فاضية
  if (d.state === 'update') {
    // شاشة تحديث مستقلة: نفس شاشة التثبيت بالعنوان والشكل نفسه، من غير أي سطر إضافي
    el('install-title').textContent = 'تحديث بسيط';
    return;
  }

  const stage = el('install-stage');
  if (stage) stage.hidden = true;
  el('install-title').hidden = true;
  el('install-hint').hidden = true;
  el('install-prog').hidden = true;
  el('install-done').hidden = true;

  if (d.state === 'same') {
    el('same-ver').textContent = d.installed || d.incoming;
    el('same-incoming').textContent = d.incoming;
    el('state-same').hidden = false;
    return;
  }
  if (d.state === 'older') {
    el('older-installed').textContent = d.installed;
    el('older-incoming').textContent = d.incoming;
    el('state-older').hidden = false;
  }
}

el('btn-close-same').addEventListener('click', () => invoke('close_app'));
el('btn-close-older').addEventListener('click', () => invoke('close_app'));

wireWindowButtons();
wireDrag();
checkInstalled();
