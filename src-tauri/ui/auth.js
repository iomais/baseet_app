// بسيط — شاشة الدخول وحساب العرض.
// كلمة المرور بتتخزن بصمة (SHA-256 بملح) في ملف الإعدادات جنب قاعدة البيانات.
// حسابين: المدير (كل حاجة) والعرض (بيشوف كل الشاشات، وممنوع يضيف أو يعدّل أو
// يحذف أو يصدّر أو يدخل الإعدادات).

let VIEWER = false;

// شاشة الدخول بقت نافذة صغيرة لوحدها. النافذة الرئيسية مش بتعرض شاشة دخول خالص،
// وبعد الدخول نافذة الدخول بتقفل والنافذة الرئيسية هي اللي بتفتح.
const LOGIN_WIN = document.documentElement.classList.contains('login-win');

// كل الأوامر اللي بتغيّر بيانات أو بتصدّر ملفات: حساب العرض ممنوع منها.
// المفتاح هنا واحد لكل البرنامج، فأي زرار أو صف أو اختصار بيحاول يغيّر حاجة
// بيترفض حتى لو كان مخفي بالـ CSS.
const WRITE_COMMANDS = new Set([
  'add_entry', 'rename_entry', 'reorder_entry', 'delete_entry', 'save_item', 'save_person',
  'set_main_account', 'add_sub', 'set_sub_person', 'rename_sub', 'reorder_sub', 'delete_sub',
  'set_sub_opening', 'inv_add_line', 'inv_edit_line', 'inv_delete_line', 'inv_undo',
  'inv_save', 'inv_delete', 'inv_note_hint',
  'tx_save_add', 'tx_save_transfer', 'tx_delete', 'voucher_save',
  'undo_run', 'recon_toggle', 'recon_set_name', 'recon_set_amount', 'recon_set_field',
  'recon_add', 'recon_remove',
  'export_stock_xlsx', 'export_statement_xlsx', 'export_account_xlsx',
  'db_export', 'db_import', 'db_reset', 'names_export', 'names_import',
  'matching_commit', 'matching_commit_opening', 'matching_service_item',
  'update_run',
]);

(function guardInvoke() {
  const core = window.__TAURI__ && window.__TAURI__.core;
  if (!core || core.__sahlGuarded) return;
  const orig = core.invoke.bind(core);
  core.invoke = (cmd, args) => {
    if (VIEWER && WRITE_COMMANDS.has(cmd)) {
      return Promise.reject('حساب عرض — الشاشات للقراءة فقط');
    }
    return orig(cmd, args || {});
  };
  core.__sahlGuarded = true;
})();

const LOGIN_EYE =
  '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M2.2 12S5.6 5.8 12 5.8 21.8 12 21.8 12 18.4 18.2 12 18.2 2.2 12 2.2 12z"/><circle cx="12" cy="12" r="3"/></svg>';
const LOGIN_BACKSPACE =
  '<svg width="21" height="21" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><g transform="translate(-0.43 0)"><path d="M21 5H9.6L3 12l6.6 7H21a1 1 0 0 0 1-1V6a1 1 0 0 0-1-1z"/><path d="M16.6 9.4l-4.6 5.2M12 9.4l4.6 5.2"/></g></svg>';
const LOGIN_KEYBOARD =
  '<svg width="21" height="21" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><rect x="2" y="6" width="20" height="12" rx="2.2"/><path d="M5.6 9.8h.01M9.2 9.8h.01M12.8 9.8h.01M16.4 9.8h.01M5.6 12.8h.01M9.2 12.8h.01M12.8 12.8h.01M16.4 12.8h.01M8 15.6h8"/></svg>';
const LOGIN_LOCK =
  '<svg width="46" height="46" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="4.5" y="10.5" width="15" height="9.8" rx="2.1"/><path d="M8 10.5V7.6a4 4 0 0 1 8 0v2.9"/><circle cx="12" cy="15.4" r="1.3" fill="currentColor" stroke="none"/></svg>';
const LOGIN_ALERT =
  '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="9.2"/><path d="M12 7.6v5.2"/><path d="M12 16.4h.01"/></svg>';

// قواعد كلمة المرور: ٦ خانات بالكتير، وحروف وأرقام إنجليزي بس.
// اللي بره القواعد بيتشال أول ما يتكتب، والملاحظة اللي تحت الخانة بتلفت النظر
// بدل ما الحرف يتشال في الخفا. الأرقام العربي (٥) بتتحول لإنجليزي (5) عشان
// الكيبورد العربي يبقى مقبول من غير ما المستخدم يغيّر لغة الكيبورد.
const PW_MAX = 6;
// النجمة في عنصر لوحدها عشان تتسنتر على خط الكلام (النجمة العادية بتطلع فوق).
// وقبلها علامة RTL عشان تطلع في أول السطر من ناحية اليمين.
const PW_HINT_STAR = '<span class="star">\u200F*</span>';
const PW_HINT = PW_HINT_STAR + '&nbsp;&nbsp;٦ خانات كحد أقصى — حروف وأرقام إنجليزية فقط';
const PW_HINT_HIT = 'المسموح حروف وأرقام إنجليزية فقط، ٦ خانات كحد أقصى';
const PW_AR_DIGITS = {
  '٠': '0', '١': '1', '٢': '2', '٣': '3', '٤': '4', '٥': '5', '٦': '6', '٧': '7', '٨': '8', '٩': '9',
  '۰': '0', '۱': '1', '۲': '2', '۳': '3', '۴': '4', '۵': '5', '۶': '6', '۷': '7', '۸': '8', '۹': '9',
};

function pwClean(value) {
  let out = '';
  for (const ch of value) {
    const c = PW_AR_DIGITS[ch] || ch;
    if (!/[A-Za-z0-9]/.test(c) || out.length >= PW_MAX) continue;
    out += c;
  }
  return out;
}

// بتمنع الكتابة بره القواعد وبتوري الملاحظة بدل ما تتجاهل الحرف في الخفا.
function pwLimit(input, hint) {
  let timer = 0;
  input.addEventListener('input', () => {
    const v = input.value;
    const ok = pwClean(v);
    if (ok === v) return;
    const start = input.selectionStart == null ? v.length : input.selectionStart;
    const keep = pwClean(v.slice(0, start)).length;
    input.value = ok;
    try { input.setSelectionRange(keep, keep); } catch (e) {}
    if (!hint) return;
    hint.textContent = PW_HINT_HIT;
    hint.classList.add('hit');
    clearTimeout(timer);
    timer = setTimeout(() => {
      hint.innerHTML = PW_HINT;
      hint.classList.remove('hit');
    }, 1600);
  });
  return input;
}

// ====================== كيبورد البرنامج ======================
// بديل كيبورد ويندوز: أرقام، حروف إنجليزي، شيفت لحرف واحد، مسح، وقفل.
// بيقعد جوه البطاقة تحت الخانات، وبيتحرك بحركة قصيرة من غير ارتداد.

const OSK_ROWS = [
  ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'],
  ['q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p'],
  ['a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l'],
  ['shift', 'z', 'x', 'c', 'v', 'b', 'n', 'm', 'back', 'close'],
];
const OSK_SHIFT =
  '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4.4 5.2 11.8h3.5v7.8h6.6v-7.8h3.5z"/></svg>';
const OSK_CLOSE =
  '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>';

function oskKey(k) {
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'osk-k';
  b.dataset.k = k;
  if (k === 'shift') {
    b.className = 'osk-k wide special shift';
    b.innerHTML = OSK_SHIFT;
    b.title = 'حرف كبير';
    b.setAttribute('aria-label', 'حرف كبير');
  } else if (k === 'back') {
    b.className = 'osk-k wide special';
    b.innerHTML = LOGIN_BACKSPACE;
    b.title = 'مسح آخر حرف';
    b.setAttribute('aria-label', 'مسح آخر حرف');
  } else if (k === 'close') {
    b.className = 'osk-k special';
    b.innerHTML = OSK_CLOSE;
    b.title = 'قفل الكيبورد';
    b.setAttribute('aria-label', 'قفل الكيبورد');
  } else {
    b.textContent = k;
  }
  return b;
}

function oskBuild() {
  const box = document.createElement('div');
  box.className = 'osk';
  OSK_ROWS.forEach((row) => {
    const r = document.createElement('div');
    r.className = 'osk-row';
    row.forEach((k) => r.appendChild(oskKey(k)));
    box.appendChild(r);
  });
  return box;
}

// target(): الخانة اللي بيتكتب فيها. الحروف بتتحط في مكان المؤشر، والمسح بيشيل
// الحرف اللي قبله. بنستخدم أمر الإدخال بتاع المتصفح عشان أي فلتر على الخانة يشتغل.
function oskWire(box, target) {
  let shift = false;
  const shiftKey = box.querySelector('.osk-k[data-k="shift"]');
  const setShift = (on) => {
    shift = on;
    shiftKey.classList.toggle('on', on);
    box.querySelectorAll('.osk-k[data-k]').forEach((b) => {
      const k = b.dataset.k;
      if (k.length === 1 && k >= 'a' && k <= 'z') b.textContent = on ? k.toUpperCase() : k;
    });
  };
  const put = (text) => {
    const f = target();
    if (!f) return;
    f.focus();
    if (!document.execCommand('insertText', false, text)) {
      f.value += text;
      f.dispatchEvent(new Event('input', { bubbles: true }));
    }
  };
  const back = () => {
    const f = target();
    if (!f) return;
    f.focus();
    const at = f.selectionStart == null ? f.value.length : f.selectionStart;
    if (at === 0) return;
    f.setSelectionRange(at - 1, at);
    if (!document.execCommand('delete')) {
      f.value = f.value.slice(0, at - 1) + f.value.slice(at);
      f.dispatchEvent(new Event('input', { bubbles: true }));
      f.setSelectionRange(at - 1, at - 1);
    }
  };
  // من غير preventDefault على mousedown التركيز كان هيسيب الخانة
  box.addEventListener('mousedown', (e) => {
    if (e.target.closest('.osk-k')) e.preventDefault();
  });
  box.addEventListener('click', (e) => {
    const b = e.target.closest('.osk-k');
    if (!b) return;
    const k = b.dataset.k;
    if (k === 'shift') { setShift(!shift); return; }
    if (k === 'back') { back(); return; }
    if (k === 'close') { box.classList.remove('open'); return; }
    put(shift ? k.toUpperCase() : k);
    if (shift) setShift(false);
  });
  return box;
}

// ====================== طول نافذة الدخول ======================
// النافذة بتاخد طول المحتوى بالظبط: شاشة الدخول 496 (زي الموك أب)، وشاشة أول
// تشغيل وشاشة «البرنامج مقفول» أطول على قد محتواهم. والكيبورد بيزوّد 160.
const LOGIN_OSK_H = 160;
let loginBase = 496;

function loginHeight(height, animate) {
  if (!LOGIN_WIN) return;
  tauriInvoke('login_height', { height: height, animate: !!animate }).catch(() => {});
}

// بنقيس والمحتوى مقفول (الكيبورد لو مفتوح بيتشال من الحساب) عشان الأساس يثبت
function loginMeasure() {
  if (!LOGIN_WIN) return;
  const col = document.querySelector('.login-col');
  if (!col) return;
  const osk = col.querySelector('.osk.open');
  const extra = osk ? osk.offsetHeight + 10 : 0;
  loginBase = Math.max(496, Math.ceil(52 + 44 + col.scrollHeight - extra));
  loginHeight(loginBase + (osk ? LOGIN_OSK_H : 0), false);
}

// فتح/قفل الكيبورد: النافذة تطول معاه وتقصر بنفس الحركة (180 مللي)
function oskToggle(box, btn) {
  const open = !box.classList.contains('open');
  box.classList.toggle('open', open);
  if (btn) btn.setAttribute('aria-expanded', open ? 'true' : 'false');
  loginHeight(loginBase + (open ? LOGIN_OSK_H : 0), true);
  return open;
}

function loginBody(html) {
  el('login-body').innerHTML = html;
}

function loginError(text) {
  const box = el('login-err');
  if (!box) return;
  el('login-err-text').textContent = text || '';
  box.hidden = !text;
}

// ====================== الشاشات الثلاث ======================

function renderLogin(st) {
  // الحساب اللي مفيش عليه كلمة مرور بيدخل من غير خانة (المدير كمان لو اتشالت).
  const adminNeedsPw = !!(st && st.admin_set && st.admin_ready && !st.admin_off);
  const viewerNeedsPw = !!(st && st.viewer_set);
  loginBody(`
    <div class="login-title">تسجيل الدخول</div>
    <label class="login-fld"><span>الحساب</span>
      <select id="login-account">
        <option value="admin">المدير</option>
        <option value="viewer">عرض</option>
      </select>
    </label>
    <label class="login-fld" id="login-pw-fld"><span>كلمة المرور</span>
      <div class="login-pw">
        <input type="password" id="login-pw" autocomplete="off" />
        <button class="login-eye" id="login-eye" type="button" title="إظهار كلمة المرور" aria-label="إظهار كلمة المرور">${LOGIN_EYE}</button>
      </div>
      <div class="login-err" id="login-err" hidden>${LOGIN_ALERT}<span id="login-err-text"></span></div>
    </label>
    <div class="login-actions">
      <button class="login-btn" id="login-go" type="button">دخول</button>
      <button class="login-iconbtn" id="login-back" type="button" title="مسح آخر حرف" aria-label="مسح آخر حرف">${LOGIN_BACKSPACE}</button>
      <button class="login-iconbtn" id="login-kb" type="button" title="إظهار الكيبورد" aria-label="إظهار الكيبورد">${LOGIN_KEYBOARD}</button>
    </div>
  `);

  const pw = el('login-pw');
  el('login-eye').addEventListener('click', () => {
    pw.type = pw.type === 'password' ? 'text' : 'password';
    pw.focus();
  });
  // مسح آخر حرف من كلمة المرور
  el('login-back').addEventListener('click', () => {
    pw.value = pw.value.slice(0, -1);
    pw.focus();
  });
  // كيبورد البرنامج: نفس الزرار بيفتحه ويقفله
  const osk = oskWire(oskBuild(), () => pw);
  el('login-body').querySelector('.login-actions').after(osk);
  const kbBtn = el('login-kb');
  kbBtn.setAttribute('aria-expanded', 'false');
  kbBtn.addEventListener('click', () => {
    if (oskToggle(osk, kbBtn)) pw.focus();
  });
  el('login-go').addEventListener('click', doLogin);
  pw.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') doLogin();
  });
  pw.addEventListener('input', () => {
    el('login-pw-fld').classList.remove('bad');
    loginError('');
  });

  // تبديل الحساب: لو عرض ومفيش عليه كلمة مرور، الخانة والكيبورد بيختفوا
  const acc = el('login-account');
  const pwFld = el('login-pw-fld');
  const syncAccount = () => {
    const isViewer = acc.value === 'viewer';
    const free = isViewer ? !viewerNeedsPw : !adminNeedsPw;
    pwFld.hidden = free;
    el('login-back').hidden = free;
    el('login-kb').hidden = free;
    if (free) {
      osk.classList.remove('open');
      kbBtn.setAttribute('aria-expanded', 'false');
      requestAnimationFrame(loginMeasure);
      pw.value = '';
      loginError('');
      el('login-go').focus();
    } else {
      pw.focus();
    }
  };
  acc.addEventListener('change', syncAccount);
  syncAccount();
  requestAnimationFrame(loginMeasure);
}

function renderSetup(withData) {
  loginBody(`
    <div class="login-title">إنشاء كلمة مرور المدير</div>
    <p class="login-note">${withData ? 'البرنامج يحتوي على بيانات بالفعل — عيّن كلمة مرور للمدير لحمايتها' : 'أول تشغيل — عيّن كلمة مرور للمدير'}</p>
    <label class="login-fld"><span>كلمة المرور</span>
      <div class="login-pw">
        <input type="password" id="setup-pw" autocomplete="off" spellcheck="false" autocapitalize="off" />
        <button class="login-eye" id="setup-eye" type="button" title="إظهار كلمة المرور" aria-label="إظهار كلمة المرور">${LOGIN_EYE}</button>
      </div>
    </label>
    <label class="login-fld"><span>تأكيد كلمة المرور</span>
      <div class="login-pw">
        <input type="password" id="setup-pw2" autocomplete="off" spellcheck="false" autocapitalize="off" />
        <button class="login-eye" id="setup-eye2" type="button" title="إظهار كلمة المرور" aria-label="إظهار كلمة المرور">${LOGIN_EYE}</button>
      </div>
    </label>
    <div class="login-hint" id="setup-hint">${PW_HINT}</div>
    <div class="login-err" id="login-err" hidden>${LOGIN_ALERT}<span id="login-err-text"></span></div>
    <div class="login-actions">
      <button class="login-btn" id="setup-go" type="button">بدء</button>
      <button class="login-iconbtn" id="setup-back" type="button" title="مسح آخر حرف" aria-label="مسح آخر حرف">${LOGIN_BACKSPACE}</button>
      <button class="login-iconbtn" id="setup-kb" type="button" title="إظهار الكيبورد" aria-label="إظهار الكيبورد">${LOGIN_KEYBOARD}</button>
    </div>
  `);

  const a = el('setup-pw');
  const b = el('setup-pw2');
  pwLimit(a, el('setup-hint'));
  pwLimit(b, el('setup-hint'));
  const eye = (btn, input) => {
    el(btn).addEventListener('click', () => {
      input.type = input.type === 'password' ? 'text' : 'password';
      input.focus();
    });
  };
  eye('setup-eye', a);
  eye('setup-eye2', b);

  // مسح آخر حرف من الخانة اللي بيتكتب فيها (أو خانة التأكيد لو فيها نص)
  el('setup-back').addEventListener('click', () => {
    const act = document.activeElement;
    const t = (act === a || act === b) ? act : (b.value ? b : a);
    t.value = t.value.slice(0, -1);
    t.focus();
  });
  // كيبورد البرنامج: بيتكتب في الخانة اللي المؤشر واقف فيها
  const osk = oskWire(oskBuild(), () => {
    const act = document.activeElement;
    return act === a || act === b ? act : b.value ? b : a;
  });
  el('login-body').querySelector('.login-actions').after(osk);
  const kbBtn = el('setup-kb');
  kbBtn.setAttribute('aria-expanded', 'false');
  kbBtn.addEventListener('click', () => {
    const open = oskToggle(osk, kbBtn);
    if (open) {
      const act = document.activeElement;
      (act === a || act === b ? act : a).focus();
    }
  });

  const save = async () => {
    loginError('');
    if (!a.value) {
      loginError('أدخل كلمة المرور');
      a.focus();
      return;
    }
    if (a.value !== b.value) {
      loginError('كلمتا المرور غير متطابقتين');
      b.focus();
      return;
    }
    try {
      await tauriInvoke('auth_setup', { password: a.value });
      // بعد ما كلمة المرور اتعيّنت، الدخول بيتم بالحساب المدير عشان الجلسة تتسجّل في البرنامج
      const role = await tauriInvoke('auth_login', { account: 'admin', password: a.value });
      if (LOGIN_WIN) {
        await tauriInvoke('login_done');
        return;
      }
      await enterApp(role);
    } catch (e) {
      loginError(typeof e === 'string' ? e : (e && e.message) || 'تعذّر حفظ كلمة المرور');
    }
  };
  el('setup-go').addEventListener('click', save);
  [a, b].forEach((f) => {
    f.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') save();
    });
  });
  a.focus();
  requestAnimationFrame(loginMeasure);
}

// البيانات موجودة وكلمة المرور ضايعة: البرنامج يقفل، مش يعمل كلمة مرور جديدة
function renderRefused() {
  loginBody(`
    <div class="login-lock">${LOGIN_LOCK}</div>
    <div class="login-title bad">البرنامج مقفول</div>
    <p class="login-text">قاعدة البيانات فيها بيانات، لكن سجل كلمة المرور مش موجود. عشان بياناتك تفضل محمية، البرنامج مش هيفتح ومش هيعمل كلمة مرور جديدة من نفسه.</p>
    <p class="login-note">لو كلمة المرور ضاعت: رجّع نسخة احتياطية فيها كلمة المرور، أو ارجع اللي عمل البرنامج.</p>
    <button class="login-btn wide" id="refuse-close" type="button">إغلاق</button>
  `);
  el('refuse-close').addEventListener('click', () => requestClose());
  requestAnimationFrame(loginMeasure);
}

// ====================== الدخول ======================

async function doLogin() {
  loginError('');
  el('login-pw-fld').classList.remove('bad');
  const account = el('login-account').value;
  const password = el('login-pw').value;
  try {
    const role = await tauriInvoke('auth_login', { account, password });
    // نافذة الدخول بتقول للبرنامج يفتح نافذته الرئيسية وتقفل هي
    if (LOGIN_WIN) {
      await tauriInvoke('login_done');
      return;
    }
    await enterApp(role);
  } catch (e) {
    // لو الخانة كانت مخفية (حساب من غير كلمة مرور) نرجّعها عشان يكتب
    const fld = el('login-pw-fld');
    if (fld) fld.hidden = false;
    if (fld) fld.classList.add('bad');
    loginError(typeof e === 'string' ? e : (e && e.message) || 'كلمة المرور غير صحيحة');
    el('login-pw').focus();
    el('login-pw').select();
  }
}

async function enterApp(role) {
  VIEWER = role === 'viewer';
  document.body.classList.toggle('viewer', VIEWER);
  const mark = el('viewer-mark');
  if (mark) mark.hidden = !VIEWER;
  document.body.classList.remove('locked');
  el('login-screen').hidden = true;
  loginBody('');
  await reloadAll();
}

// ====================== البداية ======================

el('login-x').addEventListener('click', () => requestClose());

// النافذة الرئيسية: شاشة الدخول بقت نافذة لوحدها، فمفيش شاشة دخول هنا خالص.
// بنسأل بس: فيه حد داخل؟ لو أيوه نفتح البرنامج على طول، ولو لأ بنستنى إشارة
// نافذة الدخول (baseet-login) — ومعاها بنسأل تاني مع أي تركيز للنافذة كضمان.
async function sessionReady() {
  if (!document.body.classList.contains('locked')) return;
  let role = null;
  try {
    role = await tauriInvoke('auth_role');
  } catch (e) {
    role = null;
  }
  if (role) await enterApp(role);
}

function watchLoginWindow() {
  sessionReady();
  const api = window.__TAURI__;
  if (api && api.event && api.event.listen) {
    api.event.listen('baseet-login', sessionReady).catch(() => {});
  }
  window.addEventListener('focus', sessionReady);
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) sessionReady();
  });
}

(async function loginStart() {
  document.body.classList.add('locked');
  if (!LOGIN_WIN) {
    watchLoginWindow();
    return;
  }
  el('login-screen').hidden = false;
  let st;
  try {
    st = await tauriInvoke('auth_state');
  } catch (e) {
    renderRefused();
    return;
  }
  // فيه بيانات ومفيش كلمة مرور (أو بصمتها ضايعة): البرنامج مقفول
  if (st.admin_set && st.admin_ready) {
    renderLogin(st);
    return;
  }
  // أول تشغيل: لسه مفيش كلمة مرور للمدير → نعملها
  if (!st.admin_set) {
    renderSetup(!!st.has_data);
    return;
  }
  // كلمة مرور المدير اتشالت من الإعدادات: شاشة الدخول بتفضل ظاهرة زي العادة،
  // والحساب اللي مفيش عليه كلمة مرور بيدخل من غير خانة.
  if (st.admin_off) {
    renderLogin(st);
    return;
  }
  // العلامة موجودة والبصمة ضايعة: البرنامج يقفل، مش يعمل كلمة مرور جديدة من نفسه
  renderRefused();
})();

// ====================== حساب العرض: منع التعديل من أي مكان ======================

// العناصر اللي بتفتح تعديل أو بتسحب وترتّب: بنمنعها في حساب العرض
const VIEWER_BLOCKED =
  '#columns .row, #inv-lines tr, #st-rows tr, #acc-stmt-rows tr, #view-recon input, .trash';

function viewerBlock(e) {
  if (!VIEWER) return;
  const hit = e.target && e.target.closest ? e.target.closest(VIEWER_BLOCKED) : null;
  if (!hit) return;
  e.preventDefault();
  e.stopPropagation();
  setStatus('حساب عرض — الشاشات للقراءة فقط', true);
}

document.addEventListener('click', viewerBlock, true);
document.addEventListener('mousedown', viewerBlock, true);
