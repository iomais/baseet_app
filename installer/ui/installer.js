// مثبت بسيط — نافذة السحب والإفلات.
// تسحب أيقونة «بسيط» على فولدر «التطبيقات»، وأول ما تفلت يبدأ التثبيت.

const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args || {});
const el = (id) => document.getElementById(id);

let busy = false;
// وقت آخر مرة اتفتحت قائمة التطبيقات — عشان ضغطتين ورا بعض يفتحوا مرة واحدة
let openedAt = 0;

// رسالة تحت في نفس مكان رسالة التثبيت
function setHint(text) {
  const hint = el('install-hint');
  if (!hint) return;
  hint.hidden = false;
  hint.classList.add('bad');
  hint.textContent = text;
}

function setProgress(pct) {
  const n = Math.max(0, Math.min(100, Math.round(pct || 0)));
  const fill = el('install-bar-fill');
  if (fill) fill.style.width = n + '%';
  const tag = el('install-pct');
  if (tag) tag.textContent = n + '%';
}


// مسار النسخة المحمولة (بيتفك من الحزمة مرة واحدة)
let portablePathPromise = null;
function portablePathOnce() {
  if (!portablePathPromise) {
    portablePathPromise = invoke('portable_exe').catch(() => '');
  }
  return portablePathPromise;
}

// صورة السحب اللي ويندوز بيعرضها مع المؤشر: أيقونة البرنامج نفسها (PNG base64)
let ICON_DATA_URL = '';
const ICON_FALLBACK =
  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==';

// صورة السحب بتتعمل بمقاس الأيقونة اللي في النافذة بالظبط (× كثافة الشاشة)، لأن
// ويندوز بياخد مقاس الصورة بالبكسل كما هي — لو بعتنا الـPNG الأصلي (128) والأيقونة 84
// على الشاشة، الصورة اللي بتمشي مع المؤشر بتبان أكبر من الأيقونة.
let RAW_ICON_URL = '';

async function buildDragIcon() {
  try {
    const res = await fetch('app-icon.png');
    const blob = await res.blob();
    RAW_ICON_URL = await new Promise((resolve, reject) => {
      const fr = new FileReader();
      fr.onload = () => resolve(String(fr.result));
      fr.onerror = reject;
      fr.readAsDataURL(blob);
    });
    const icon = el('install-icon');
    const rect = icon ? icon.getBoundingClientRect() : null;
    const dpr = window.devicePixelRatio || 1;
    const w = Math.max(1, Math.round(((rect && rect.width) || 84) * dpr));
    const h = Math.max(1, Math.round(((rect && rect.height) || 84) * dpr));
    const img = new Image();
    img.src = RAW_ICON_URL;
    await new Promise((resolve, reject) => {
      img.onload = resolve;
      img.onerror = reject;
    });
    const canvas = document.createElement('canvas');
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('canvas');
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(img, 0, 0, w, h);
    ICON_DATA_URL = canvas.toDataURL('image/png');
  } catch (e) {
    ICON_DATA_URL = RAW_ICON_URL;
  }
}

// سحب الملف بره النافذة: أمر الإضافة، وبنسقط لنداء مباشر لو الدالة الجاهزة مش موجودة
async function dragOut() {
  const path = await portablePathOnce();
  if (!path) return;
  const image = ICON_DATA_URL || ICON_FALLBACK;
  const tauri = window.__TAURI__ || {};
  try {
    if (tauri.drag && tauri.drag.startDrag) {
      await tauri.drag.startDrag({ item: [path], icon: image, mode: 'copy' }, () => {});
      return;
    }
    const core = tauri.core;
    const ch = new core.Channel();
    ch.onmessage = () => {};
    await core.invoke('plugin:drag|start_drag', {
      item: [path],
      image: image,
      options: { mode: 'copy' },
      onEvent: ch,
    });
  } catch (err) {
    setHint('مقدرناش نبدأ السحب — جرّب تفلت الأيقونة على المجلد أو اضغط Enter.');
  }
}

function wireDrag() {
  const icon = el('install-icon');
  const folder = el('install-apps');
  // ملاحظة: مفيش أي فك للحزمة وقت الفتح — بيتفك أول ما يبدأ سحب فعلًا (dragOut)
  // سحب حقيقي بنظام التشغيل: WebView2 مش بيعمل ملف من DownloadURL (اتجرب على ويندوز
  // ومفيش حاجة بتتنسخ)، فبنستخدم إضافة drag (CrabNebula) اللي بتنادي DoDragDrop
  // بـCF_HDROP — يعني ويندوز نفسه هو اللي بينقل الملف لسطح المكتب أو أي فولدر.
  // بنلغي سحب الويب خالص (preventDefault) عشان مفيش سحبين في نفس الوقت.
  icon.addEventListener('dragstart', (e) => {
    e.preventDefault();
    if (busy) return;
    icon.classList.add('lifted');
    dragOut().finally(() => icon.classList.remove('lifted'));
  });

  icon.addEventListener('dragend', () => {
    icon.classList.remove('lifted');
    folder.classList.remove('hot');
  });

  // فوق المجلد: بيكبر ويفتح. الإفلات عليه: تثبيت (زي الأول بالظبط).
  folder.addEventListener('dragover', (e) => {
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
    folder.classList.add('hot');
  });

  folder.addEventListener('dragleave', (e) => {
    // بنشيل التكبیر بس لو المؤشر خرج من المجلد نفسه، مش وهو بينتقل بين عنصر وعنصر جواه
    if (!e.relatedTarget || !folder.contains(e.relatedTarget)) folder.classList.remove('hot');
  });

  folder.addEventListener('drop', (e) => {
    e.preventDefault();
    folder.classList.remove('hot');
    if (!busy) startInstall();
  });

  // طريق تاني للكيبورد
  folder.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && !busy) startInstall();
  });

  // ضغطة واحدة على المجلد بتفتح قائمة التطبيقات المثبتة. السحب مش بيطلع ضغطة
  // (الـdrag بيلغي الـclick)، فمفيش تعارض بين الاتنين.
  folder.addEventListener('click', (e) => {
    if (busy) return; // التثبيت شغال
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
buildDragIcon();
wireDrag();
checkInstalled();

// أول ما الصفحة ترسم: بنبلغ البرنامج عشان حرس الفتح ميطّلعش رسالة غلط
requestAnimationFrame(() => {
  invoke('frontend_ready').catch(() => {});
});
