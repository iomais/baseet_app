// بسيط — واجهة سطح المكتب (Tauri). التبويب الأول: الأصناف والحسابات والخزائن.
// كل المنطق والحفظ في baseet_core عبر أوامر Tauri؛ الملف ده عرض وتفاعل فقط.

const tauriInvoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args || {});

// بعد أي أمر بيغيّر البيانات بنحدّث حالة زر التراجع العام
const invoke = async (cmd, args) => {
  const out = await tauriInvoke(cmd, args || {});
  if (cmd !== 'undo_state' && cmd !== 'undo_run') refreshUndo();
  return out;
};

const KINDS = [
  { kind: 'persons', title: 'الأشخاص', list: 'persons', placeholder: 'اكتب الاسم' },
  { kind: 'treasuries', title: 'الخزائن', list: 'treasuries', placeholder: 'اكتب الاسم' },
  { kind: 'accounts', title: 'الحسابات', list: 'accounts', placeholder: 'اكتب الاسم' },
  { kind: 'items', title: 'الأصناف', list: 'items', placeholder: 'اكتب الاسم' },
];

const state = { lists: null, dragging: null };

// ليستة واحدة مشتركة بين التبويبات: أي إضافة أو تعديل بيتحدّث في كل النسخ،
// فأي حساب أو صنف جديد يبان على طول في الفواتير والخزينة والاستيراد من matching.
function setLists(dto) {
  state.lists = dto;
  if (typeof invState !== 'undefined') invState.lists = dto;
  if (typeof stState !== 'undefined') stState.lists = dto;
  return dto;
}

// بنقرا الليستة من قاعدة البيانات من جديد، مش من نسخة قديمة في الذاكرة
async function freshLists() {
  return setLists(await invoke('lists'));
}

const el = (id) => document.getElementById(id);

// ====================== مفيش اقتراحات أوتوماتيك في أي خانة ======================
// المتصفح/WebView بيفتكر اللي اتكتب في الخانات ويقترحه؛ بنقفل ده على كل خانة في البرنامج،
// وأي خانة بتتضاف بعد كده (نوافذ وجداول جديدة) بتتقفل أول ما تتضاف.
const AC_TOKEN = Math.random().toString(36).slice(2, 8);
let acSeq = 0;
function noAutocomplete(node) {
  if (!node || node.nodeType !== 1) return;
  const fields = [];
  if (node.matches('input, textarea, select, form')) fields.push(node);
  node.querySelectorAll('input, textarea, select, form').forEach((e) => fields.push(e));
  fields.forEach((e) => {
    e.setAttribute('autocomplete', 'off');
    e.setAttribute('autocorrect', 'off');
    e.setAttribute('autocapitalize', 'off');
    // اسم الخانة بيتغير كل مرة البرنامج يفتح، فمفيش قيمة قديمة متطابقة تتقترح
    const type = (e.getAttribute('type') || '').toLowerCase();
    if (type !== 'radio' && type !== 'checkbox') {
      e.setAttribute('name', 'f' + AC_TOKEN + '_' + acSeq++);
    }
  });
}
noAutocomplete(document.body);
new MutationObserver((muts) => {
  muts.forEach((m) => {
    m.addedNodes.forEach((n) => noAutocomplete(n));
  });
}).observe(document.body, { childList: true, subtree: true });

// ====================== حقول التاريخ بصيغة يوم/شهر/سنة ======================
// الحقل بيتعرض dd/mm/yyyy، والقيمة اللي بتتبعت للباك-إند بتتحفظ ISO في data-iso.
const AR_DIGITS = '٠١٢٣٤٥٦٧٨٩';
const FA_DIGITS = '۰۱۲۳۴۵۶۷۸۹';
function dateDigits(s) {
  return String(s || '').replace(/[٠-٩۰-۹]/g, (d) => {
    const i = AR_DIGITS.indexOf(d);
    if (i >= 0) return String(i);
    const j = FA_DIGITS.indexOf(d);
    return j >= 0 ? String(j) : d;
  });
}
// «13/12/2026» أو «13-12-2026» → «2026-12-13»، وأي حاجة غلط → ''
function dmyToIso(v) {
  const s = dateDigits(v).trim().replace(/[.\-]/g, '/').replace(/\s+/g, '');
  const m = s.match(/^(\d{1,2})\/(\d{1,2})\/(\d{4})$/);
  if (!m) return '';
  const d = Number(m[1]), mo = Number(m[2]), y = Number(m[3]);
  if (mo < 1 || mo > 12 || d < 1 || d > 31 || y < 1900 || y > 2200) return '';
  const dt = new Date(y, mo - 1, d);
  if (dt.getFullYear() !== y || dt.getMonth() !== mo - 1 || dt.getDate() !== d) return '';
  return y + '-' + String(mo).padStart(2, '0') + '-' + String(d).padStart(2, '0');
}
// المؤشر الأخضر تحت التابات: بيتحرك بنعومة للتاب اللي الماوس عليه،
// ويرجع لمكان التاب المفتوح لما الماوس يسيب التابات
function tabInkTo(tab, animate) {
  const bar = tab && tab.closest('.tabs');
  if (!bar) return;
  const ink = bar.querySelector('.tab-ink');
  if (!ink) return;
  const b = bar.getBoundingClientRect();
  const r = tab.getBoundingClientRect();
  if (!animate) ink.style.transition = 'none';
  ink.style.width = r.width + 'px';
  ink.style.left = r.left - b.left + 'px';
  if (!animate) {
    // نثبت القيمة الجديدة قبل ما نرجّع الحركة
    void ink.offsetWidth;
    ink.style.transition = '';
  }
}

function syncTabInk(animate) {
  const active = document.querySelector('.tabs .tab.active');
  if (active) tabInkTo(active, animate);
}

// الماوس وهو بيلف على التابات: المؤشر بيتزحلق معاه
function bindTabInk() {
  document.querySelectorAll('.tabs').forEach((bar) => {
    bar.addEventListener('mouseover', (e) => {
      const t = e.target.closest ? e.target.closest('.tab') : null;
      if (t && !t.disabled) tabInkTo(t, true);
    });
    bar.addEventListener('mouseleave', () => syncTabInk(true));
  });
}

function isoToDmy(iso) {
  const p = String(iso || '').split('-');
  return p.length === 3 ? p[2] + '/' + p[1] + '/' + p[0] : '';
}
function setDateField(id, iso) {
  const e = el(id);
  if (!e) return;
  e.value = isoToDmy(iso);
  e.dataset.iso = iso || '';
}
function getDateField(id) {
  const e = el(id);
  if (!e) return '';
  const typed = dmyToIso(e.value);
  return typed || e.dataset.iso || '';
}
// بعد الكتابة: نظّب الشكل أو رجّع القيمة القديمة لو مش مفهومة
function tidyDateField(id) {
  const e = el(id);
  if (!e) return;
  const iso = dmyToIso(e.value);
  if (iso) {
    e.value = isoToDmy(iso);
    e.dataset.iso = iso;
    e.classList.remove('bad');
  } else if (!e.value.trim()) {
    e.value = isoToDmy(e.dataset.iso || '');
  } else {
    e.classList.add('bad');
  }
}
function bindDateField(id, onChange) {
  const e = el(id);
  if (!e) return;
  attachDatePicker(e);
  e.addEventListener('blur', () => { tidyDateField(id); if (onChange) onChange(); });
  e.addEventListener('keydown', (ev) => {
    if (ev.key === 'Enter') { tidyDateField(id); if (onChange) onChange(); }
  });
  // التاريخ اللي بيتختار من التقويم بيوصل هنا
  e.addEventListener('change', () => { tidyDateField(id); if (onChange) onChange(); });
}

// بيربط خانتين «من/إلى»: «إلى» ما ينفعش يبقى قبل «من» — التقويم بيعطّل الأيام
// اللي قبل «من»، ولو «من» اتغيّر لتاريخ بعد «إلى» بيتظبط «إلى» على نفس اليوم
function linkDateRange(fromId, toId) {
  const from = el(fromId);
  const to = el(toId);
  if (!from || !to) return;
  const f = isoOf(from);
  to.dataset.minIso = f || '';
  if (!f) return;
  const t = isoOf(to);
  if (t && t < f) {
    to.value = isoToDmy(f);
    to.dataset.iso = f;
    to.classList.remove('bad');
  }
}

function setStatus(text, isError) {
  const box = el('status');
  box.textContent = text || '';
  box.classList.toggle('error', !!isError);
}

function showError(err) {
  const text = typeof err === 'string' ? err : (err && err.message) || String(err);
  setStatus(text, true);
}

// فشل الحذف: كلمتين بس + السبب (زي «مستخدم في فواتير») في نفس السطر
function showDeleteError(err) {
  const text = typeof err === 'string' ? err : (err && err.message) || String(err);
  setStatus('فشل الحذف: ' + text, true);
}

async function refresh() {
  try {
    setLists(await invoke('lists'));
    render();
  } catch (err) {
    showError(err);
  }
}

// ====================== العرض ======================

function render() {
  const root = el('columns');
  root.textContent = '';
  KINDS.forEach((cfg) => root.appendChild(renderColumn(cfg)));
}

function renderColumn(cfg) {
  const items = (state.lists && state.lists[cfg.list]) || [];
  const col = document.createElement('section');
  col.className = 'col';
  col.dataset.kind = cfg.kind;

  const head = document.createElement('div');
  head.className = 'col-head';
  const title = document.createElement('span');
  title.className = 'col-title';
  title.textContent = cfg.title;
  const count = document.createElement('span');
  count.className = 'col-count';
  count.textContent = String(items.length);
  head.append(title, count);

  const body = document.createElement('div');
  body.className = 'col-body';
  items.forEach((item, index) => body.appendChild(renderRow(cfg, item, index)));

  const add = document.createElement('div');
  add.className = 'addrow';
  const input = document.createElement('input');
  input.type = 'text';
  input.placeholder = cfg.placeholder;
  input.dataset.kind = cfg.kind;
  const btn = document.createElement('button');
  btn.type = 'button';
  btn.textContent = 'إضافة';
  const submit = () => addEntry(cfg.kind, input);
  btn.addEventListener('click', submit);
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') submit();
  });
  add.append(input, btn);

  col.append(head, body, add);
  return col;
}

function renderRow(cfg, item, index) {
  const row = document.createElement('div');
  row.className = 'row';
  row.dataset.kind = cfg.kind;
  row.dataset.index = String(index);

  const num = document.createElement('span');
  num.className = 'num';
  num.textContent = String(index + 1);

  const name = document.createElement('span');
  name.className = 'name';
  name.textContent = item.name;

  row.append(num, name);

  if (cfg.kind === 'items' && item.service) {
    const b = document.createElement('span');
    b.className = 'badge grey';
    b.textContent = 'خدمي';
    row.appendChild(b);
  }
  if (cfg.kind === 'accounts' && item.subs && item.subs.length) {
    const b = document.createElement('span');
    b.className = 'badge';
    b.textContent = item.subs.length + ' فرعي';
    row.appendChild(b);
  }
  if (cfg.kind === 'persons') {
    const roles = [];
    if (item.customer) roles.push('عميل');
    if (item.supplier) roles.push('مورد');
    if (item.employee) roles.push('موظف');
    if (roles.length) {
      const b = document.createElement('span');
      b.className = 'badge';
      b.textContent = roles.join(' · ');
      row.appendChild(b);
    }
  }

  // الحساب الرئيسي: المستخدم بيختاره من نافذة بيانات الحساب، وهنا شارة للعرض بس (مش قابلة للضغط)
  if (cfg.kind === 'accounts') {
    const marked = !!(state.lists && state.lists.main_account === item.id);
    const effective = !!(state.lists && state.lists.main_account_effective === item.id);
    if (marked || effective) {
      const b = document.createElement('span');
      b.className = 'badge' + (marked ? '' : ' grey');
      b.textContent = marked ? 'رئيسي' : 'افتراضي';
      b.title = 'الحساب الرئيسي — يسير عليه الاستيراد من ملف الحسابات الخارجي والفواتير الجديدة';
      row.appendChild(b);
    }
  }

  row.addEventListener('click', () => {
    if (ptrJustDragged) return;
    openDialog(cfg.kind, index);
  });
  makeDraggable(row, {
    selector: '.row',
    accept: (t) => t.dataset.kind === cfg.kind,
    trash: true,
    onDrop: (t) => reorder(cfg.kind, index, Number(t.dataset.index)),
    onTrash: () => remove(cfg.kind, index),
  });

  return row;
}

// ====================== العمليات ======================

async function addEntry(kind, input) {
  const name = input.value.trim();
  if (!name) {
    setStatus('اكتب اسمًا أولًا', true);
    input.focus();
    return;
  }
  try {
    setLists(await invoke('add_entry', { kind, name }));
    input.value = '';
    setStatus('تمت الإضافة');
    render();
    const again = document.querySelector('.addrow input[data-kind="' + kind + '"]');
    if (again) again.focus();
  } catch (err) {
    showError(err);
  }
}

async function reorder(kind, from, to) {
  resetDrag();
  try {
    setLists(await invoke('reorder_entry', { kind, from, to }));
    setStatus('تم تغيير الترتيب');
    render();
  } catch (err) {
    showError(err);
  }
}

async function remove(kind, index) {
  resetDrag();
  try {
    setLists(await invoke('delete_entry', { kind, index }));
    setStatus('تم الحذف');
    render();
  } catch (err) {
    showDeleteError(err);
  }
}

// ====================== نافذة التعديل ======================

function openDialog(kind, index) {
  // كل نوع بيقرأ من قائمته هو: الخزينة من الخزائن والشخص من الأشخاص… إلخ
  const list = state.lists[kind] || [];
  const item = list[index];
  if (!item) return;
  if (kind === 'treasuries') {
    openTreasuryDialog(item, index);
    return;
  }
  if (kind === 'persons') {
    openPersonDialog(item, index);
    return;
  }
  if (kind === 'items') {
    openItemDialog(item, index);
    return;
  }
  openAccountDialog(item, index);
}

function dialogShell(title) {
  const box = el('dialog');
  box.textContent = '';
  box.className = 'dialog';
  // كل نافذة بتفتح في مكانها الطبيعي، مش في مكان نافذة اتسحبت قبلها،
  // وبتتسحب من عنوانها زي نافذة الإعدادات وكلمة المرور بالظبط
  box.style.transform = '';
  const h = document.createElement('h2');
  h.textContent = title;
  const err = document.createElement('div');
  err.className = 'dialog-error';
  const actions = document.createElement('div');
  actions.className = 'dialog-actions';
  box.append(h, err, actions);
  makeWindowDraggable(box, h);
  el('backdrop').hidden = false;
  return { box, err, actions };
}

function closeDialog() {
  el('backdrop').hidden = true;
  el('dialog').textContent = '';
}

function field(labelText, value) {
  const wrap = document.createElement('div');
  wrap.className = 'field';
  const label = document.createElement('label');
  label.textContent = labelText;
  const input = document.createElement('input');
  input.type = 'text';
  input.value = value || '';
  wrap.append(label, input);
  return { wrap, input };
}

// حقل تاريخ نصي بصيغة يوم/شهر/سنة، والقيمة الداخلية ISO في data-iso
function dateField(labelText, value) {
  const f = field(labelText, isoToDmy(value));
  f.input.type = 'text';
  f.input.inputMode = 'numeric';
  f.input.maxLength = 10;
  f.input.placeholder = 'يوم/شهر/سنة';
  f.input.dataset.iso = value || '';
  attachDatePicker(f.input);
  f.input.addEventListener('blur', () => tidyInput(f.input));
  f.input.addEventListener('keydown', (ev) => {
    if (ev.key === 'Enter') tidyInput(f.input);
  });
  f.input.addEventListener('change', () => tidyInput(f.input));
  return f;
}

// تنظيف أي حقل تاريخ (مش مربوط بـ id)
function tidyInput(input) {
  const iso = dmyToIso(input.value);
  if (iso) {
    input.value = isoToDmy(iso);
    input.dataset.iso = iso;
    input.classList.remove('bad');
  } else if (!input.value.trim()) {
    input.value = isoToDmy(input.dataset.iso || '');
  } else {
    input.classList.add('bad');
  }
}

// تاريخ اليوم بتوقيت الجهاز بصيغة ISO — الخانتين «من/إلى» بتبدأ بيه كل مرة
function todayIso() {
  const d = new Date();
  return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0');
}

// القيمة ISO لأي حقل تاريخ
function isoOf(input) {
  return dmyToIso(input.value) || input.dataset.iso || '';
}

// تأكيد جوه البرنامج بدل نافذة المتصفح (نقطة ٩).
// النافذة دي طبقة لوحدها فوق أي نافذة مفتوحة، مش بتاخد مكان نافذة البرنامج:
// «إلغاء» بيشيل الطبقة وبس، فالنموذج اللي تحتها بيفضل مفتوح بقيمه زي ما هو.
function confirmDialog(title, text, okLabel) {
  return new Promise((resolve) => {
    const layer = document.createElement('div');
    layer.className = 'backdrop confirm-layer';
    // لو فيه نافذة مفتوحة تحتها التعتيم بيبقى أخف عشان مايبقاش أسود مرتين
    if (!el('backdrop').hidden) layer.classList.add('over-dialog');

    const box = document.createElement('div');
    box.className = 'dialog';
    const h = document.createElement('h2');
    h.textContent = title;
    const note = document.createElement('div');
    note.className = 'dialog-note';
    note.textContent = text;
    const actions = document.createElement('div');
    actions.className = 'dialog-actions';

    const done = (ok) => {
      layer.remove();
      resolve(ok);
    };
    actions.append(
      button('إلغاء', '', () => done(false)),
      button(okLabel || 'تأكيد', 'danger', () => done(true))
    );
    box.append(h, note, actions);
    // نافذة التأكيد بتتسحب من عنوانها كمان (زي باقي نوافذ البرنامج)
    makeWindowDraggable(box, h);
    layer.appendChild(box);
    document.body.appendChild(layer);
  });
}

// نافذة الإغلاق: «هل تود حفظ التعديلات؟»
// نعم = يحفظ كل التعديلات ويخرج · لا = يخرج من غير حفظ أي تعديل في الجلسة · إلغاء = يفضل فاتح
// الترتيب في RTL: نعم (أساسي) على اليمين، إلغاء في النص، لا على الشمال.
function confirmQuit() {
  return new Promise((resolve) => {
    const layer = document.createElement('div');
    layer.className = 'backdrop confirm-layer';
    if (!el('backdrop').hidden) layer.classList.add('over-dialog');

    const box = document.createElement('div');
    box.className = 'dialog';
    const h = document.createElement('h2');
    h.textContent = 'إغلاق البرنامج';
    const note = document.createElement('div');
    note.className = 'dialog-note';
    note.textContent = 'هل تود حفظ التعديلات؟';
    const actions = document.createElement('div');
    actions.className = 'dialog-actions eq';

    const done = (answer) => {
      layer.remove();
      resolve(answer);
    };
    // الترتيب في RTL: أول زر بيظهر على اليمين — «نعم» يمين، «إلغاء» في النص، «لا» على الشمال
    actions.append(
      button('نعم', 'primary', () => done('save')),
      button('إلغاء', '', () => done('cancel')),
      button('لا', 'danger', () => done('discard'))
    );
    box.append(h, note, actions);
    makeWindowDraggable(box, h);
    layer.appendChild(box);
    document.body.appendChild(layer);
  });
}

// تنفيذ قرار الإغلاق: «نعم» بيحفظ الفاتورة المفتوحة الأول (ولو الحفظ فشل ما بنقفلش)،
// «لا» بيقفل على طول (التعديلات في الذاكرة بس، والقرص ما اتلمسش)، «إلغاء» مفيش حاجة.
async function quitNow(answer) {
  if (answer === 'cancel') return;
  if (answer === 'save') {
    if (typeof invoiceHasPendingEdits === 'function' && invoiceHasPendingEdits()) {
      const ok = await invSave();
      if (!ok) return; // الحفظ فشل — بنسيب البرنامج فاتح عشان ما يضيعش الشغل
    }
  }
  invoke('app_close');
}

// هل إحنا على شاشة الدخول؟ (مفيش أي تعديل ممكن يكون حصل عليها)
function onLoginScreen() {
  const login = el('login-screen');
  return !!((login && !login.hidden) || document.body.classList.contains('locked'));
}

// هل في تعديلات فعلية تستاهل نسأل عنها؟
function hasEditsToAskAbout() {
  if (onLoginScreen()) return false;
  return typeof invoiceHasPendingEdits === 'function' && invoiceHasPendingEdits();
}

// دايلوج بسطر واحد وزرارين (نعم / لا) — للإغلاق البسيط ولتأكيد التراجع
function confirmTwo(title, note, yesLabel, noLabel, yesDanger) {
  return new Promise((resolve) => {
    const layer = document.createElement('div');
    layer.className = 'backdrop confirm-layer';
    if (!el('backdrop').hidden) layer.classList.add('over-dialog');

    const box = document.createElement('div');
    box.className = 'dialog';
    const h = document.createElement('h2');
    h.textContent = title;
    const noteEl = document.createElement('div');
    noteEl.className = 'dialog-note';
    noteEl.textContent = note;
    const actions = document.createElement('div');
    actions.className = 'dialog-actions eq';
    const done = (yes) => {
      layer.remove();
      resolve(yes);
    };
    // RTL: زر التأكيد على اليمين و«لا» على الشمال
    actions.append(
      button(yesLabel || 'نعم', yesDanger ? 'danger' : 'primary', () => done(true)),
      button(noLabel || 'لا', '', () => done(false))
    );
    box.append(h, noteEl, actions);
    makeWindowDraggable(box, h);
    layer.appendChild(box);
    document.body.appendChild(layer);
  });
}

const confirmCloseSimple = () => confirmTwo('إغلاق البرنامج', 'هل تود إغلاق البرنامج؟', 'نعم', 'لا', false);

// مسار واحد لكل طلبات الإغلاق:
// شاشة الدخول → إغلاق على طول · جوه البرنامج بدون تعديلات → نعم/لا · بتعديلات → التلات أزرار
async function handleCloseRequest() {
  if (onLoginScreen()) {
    invoke('app_close');
    return;
  }
  // فيه شغل في الجلسة (حتى لو الفواتير اتحفظت) أو تعديلات معلقة؟
  let st = { work: false, pending: false };
  try {
    st = (await invoke('session_state')) || st;
  } catch (e) {
    st = { work: hasEditsToAskAbout(), pending: false };
  }
  const hasWork = !!(st.work || st.pending || hasEditsToAskAbout());

  // جلسة فاضية تمامًا: سؤال بسيط نعم / لا
  if (!hasWork) {
    let yes = false;
    try {
      yes = await confirmCloseSimple();
    } catch (e) {
      yes = false;
    }
    if (yes) invoke('app_close');
    return;
  }

  // فيه شغل: نعم = يحفظ ويخرج · إلغاء = يرجع · لا = يتراجع عن كل الجلسة (بتأكيد تاني)
  let answer = 'cancel';
  try {
    answer = await confirmQuit();
  } catch (e) {
    answer = 'cancel';
  }
  if (answer === 'cancel') return;
  if (answer === 'save') {
    await quitNow('save');
    return;
  }
  // «لا»: ترجيع كل اللي اتعمل في الجلسة والخروج على طول (من غير أي دايلوج إضافي)
  try {
    await invoke('session_rollback');
    await reloadAll();
  } catch (e) {
    showError(e);
    return;
  }
  invoke('app_close');
}

// أي طلب إغلاق (زرار إغلاق جوه البرنامج، أو X / Alt+F4 من فوق).
// وانت واقف على دايلوج التأكيد، أي محاولة إغلاق تانية بتتجاهل خالص:
// ما بتفتحش دايلوج تاني وما بتقفلش البرنامج. الدايلوج المفتوح هو اللي بيتحكم.
let closeBusy = false;
async function requestClose() {
  if (closeBusy) return;
  closeBusy = true;
  try {
    await handleCloseRequest();
  } finally {
    closeBusy = false;
  }
}

// قفل النافذة من فوق (X) أو Alt+F4 بيسأل الأول قبل ما يقفل
(function bindQuitConfirm() {
  const api = window.__TAURI__ && window.__TAURI__.window;
  const win = api && api.getCurrentWindow ? api.getCurrentWindow() : null;
  if (!win || !win.onCloseRequested) return;
  win.onCloseRequested(async (event) => {
    // الإغلاق بيتحكم فيه الدايلوج دايمًا؛ event.preventDefault قبل أي انتظار
    event.preventDefault();
    await requestClose();
  });
})();

// علامة التاج: + في غير المختار و× في المختار، مرسومين SVG عشان يبقوا في نص سطر الاسم بالظبط
function chipSignSvg(on) {
  const d = on ? 'M2.6 2.6l6.8 6.8M9.4 2.6l-6.8 6.8' : 'M6 2.4v7.2M2.4 6h7.2';
  return (
    '<svg viewBox="0 0 12 12" width="11" height="11" aria-hidden="true">' +
    '<path d="' + d + '" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/>' +
    '</svg>'
  );
}

function check(labelText, checked) {
  const wrap = document.createElement('label');
  const box = document.createElement('input');
  box.type = 'checkbox';
  box.checked = !!checked;
  const span = document.createElement('span');
  span.textContent = labelText;
  wrap.append(box, span);
  return { wrap, box };
}

function button(text, cls, onClick) {
  const b = document.createElement('button');
  b.type = 'button';
  b.textContent = text;
  if (cls) b.className = cls;
  b.addEventListener('click', onClick);
  return b;
}

function openTreasuryDialog(item, index) {
  const { box, err, actions } = dialogShell('بيانات الخزينة');
  const name = field('اسم الخزينة', item.name);
  box.insertBefore(name.wrap, err.nextSibling);

  actions.append(
    button('حذف الخزينة', 'danger', async () => {
      const ok = await confirmDialog('حذف الخزينة', 'حذف «' + item.name + '»؟', 'حذف الخزينة');
      if (!ok) return;
      await remove('treasuries', index);
      closeDialog();
    }),
    button('إلغاء', '', closeDialog),
    button('حفظ', 'primary', async () => {
      try {
        setLists(await invoke('rename_entry', { kind: 'treasuries', index, name: name.input.value }));
        setStatus('تم الحفظ');
        closeDialog();
        render();
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    })
  );
  name.input.focus();
}

// النوع: راديو واحد بس (مورد / عميل). الشخص المسجل الاتنين في الداتا القديمة
// بيتعرض بنوع واحد مشتق (role) من غير ما نغيّر الداتا، والكتابة بتحصل وقت الحفظ بس
function radio(labelText, value, name, checked) {
  const wrap = document.createElement('label');
  wrap.className = 'radio';
  const input = document.createElement('input');
  input.type = 'radio';
  input.name = name;
  input.value = value;
  input.checked = !!checked;
  const span = document.createElement('span');
  span.textContent = labelText;
  wrap.append(input, span);
  return { wrap, input };
}

function openPersonDialog(item, index) {
  const { box, err, actions } = dialogShell('بيانات الشخص');
  // كل بيانات الشخص في سطر واحد: الاسم + النوع + موظف.
  // عميل ومورد تشيك بوكس، واحد بس منهم أو ولا واحد: تعليم واحد بيشيل التاني،
  // وموظف تشيك بوكس مستقل بيتعلم مع أي حالة.
  const name = field('اسم الشخص', item.name);
  // الداتا القديمة ممكن يكون فيها الاتنين مع بعض — بنعرض عميل وبنشيل مورد
  const wasBoth = item.customer && item.supplier;
  const customer = check('عميل', item.customer);
  const supplier = check('مورد', item.supplier && !wasBoth);
  customer.box.addEventListener('change', () => {
    if (customer.box.checked) supplier.box.checked = false;
  });
  supplier.box.addEventListener('change', () => {
    if (supplier.box.checked) customer.box.checked = false;
  });
  const employee = check('موظف', item.employee);
  const roles = document.createElement('div');
  roles.className = 'checks person-roles';
  roles.append(customer.wrap, supplier.wrap);
  const rolesField = document.createElement('div');
  rolesField.className = 'field person-kinds';
  const rolesLabel = document.createElement('label');
  rolesLabel.textContent = 'النوع';
  rolesField.append(rolesLabel, roles);
  const empField = document.createElement('div');
  empField.className = 'field person-emp';
  empField.append(employee.wrap);
  const row = document.createElement('div');
  row.className = 'field-row';
  row.append(name.wrap, rolesField, empField);
  box.insertBefore(row, err.nextSibling);

  actions.append(
    button('حذف الشخص', 'danger', async () => {
      const ok = await confirmDialog('حذف الشخص', 'حذف «' + item.name + '»؟', 'حذف الشخص');
      if (!ok) return;
      await remove('persons', index);
      closeDialog();
    }),
    button('إلغاء', '', closeDialog),
    button('حفظ', 'primary', async () => {
      try {
        setLists(await invoke('save_person', {
          id: item.id,
          name: name.input.value,
          supplier: supplier.box.checked,
          customer: customer.box.checked,
          employee: employee.box.checked,
        }));
        setStatus('تم الحفظ');
        closeDialog();
        render();
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    })
  );
  name.input.focus();
}

function openItemDialog(item, index) {
  const { box, err, actions } = dialogShell('بيانات الصنف');
  const name = field('اسم الصنف', item.name);
  const service = check('صنف خدمي (بدون كمية، خارج تقرير المخزن)', item.service);
  const serviceField = document.createElement('div');
  serviceField.className = 'field';
  serviceField.append(service.wrap);
  box.insertBefore(serviceField, err.nextSibling);
  box.insertBefore(name.wrap, err.nextSibling);

  // زي الصورة: «حفظ» و«إلغاء» تحت يمين، و«حذف الصنف» تحت شمال
  actions.append(
    button('حفظ', 'primary', async () => {
      try {
        setLists(await invoke('save_item', {
          id: item.id,
          name: name.input.value,
          service: service.box.checked,
        }));
        setStatus('تم الحفظ');
        closeDialog();
        render();
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    }),
    button('إلغاء', '', closeDialog),
    button('حذف الصنف', 'danger', async () => {
      const ok = await confirmDialog('حذف الصنف', 'حذف «' + item.name + '»؟', 'حذف الصنف');
      if (!ok) return;
      await remove('items', index);
      closeDialog();
    })
  );
  name.input.focus();
}

function personOptions(selected) {
  const sel = document.createElement('select');
  const none = document.createElement('option');
  none.value = '0';
  none.textContent = 'بدون ربط بشخص';
  sel.appendChild(none);
  ((state.lists && state.lists.persons) || []).forEach((p) => {
    const o = document.createElement('option');
    o.value = String(p.id);
    o.textContent = p.name;
    sel.appendChild(o);
  });
  sel.value = selected ? String(selected) : '0';
  return sel;
}

function openAccountDialog(item, index) {
  const { box, err, actions } = dialogShell('بيانات الحساب');
  const name = field('اسم الحساب', item.name);
  box.insertBefore(name.wrap, err.nextSibling);

  // الحساب الرئيسي: الراديو بقى جوه النافذة، وبيتطبّق مع الحفظ
  const wasMain = !!(state.lists && state.lists.main_account && state.lists.main_account === item.id);
  const mainField = document.createElement('div');
  mainField.className = 'field';
  const mainLab = document.createElement('label');
  mainLab.textContent = 'الحساب الرئيسي';
  const mainLine = document.createElement('div');
  mainLine.className = 'main-line';
  const mainRadio = document.createElement('input');
  mainRadio.type = 'radio';
  mainRadio.name = 'main-account';
  mainRadio.checked = wasMain;
  mainRadio.addEventListener('click', (e) => e.stopPropagation());
  const mainTxt = document.createElement('span');
  mainTxt.textContent = 'جعل هذا الحساب افتراضي في الفواتير';
  mainLine.append(mainRadio, mainTxt);
  mainField.append(mainLab, mainLine);
  box.insertBefore(mainField, name.wrap.nextSibling);

  const subsBox = document.createElement('div');
  subsBox.className = 'subs';
  const head = document.createElement('div');
  head.className = 'subs-head';
  const renderSubs = () => {
    const acc = state.lists.accounts[index];
    head.textContent = 'الحسابات الفرعية: ' + ((acc && acc.subs.length) || 0);
    subsBox.textContent = '';
    subsBox.appendChild(head);
    ((acc && acc.subs) || []).forEach((sub, i) => {
      const row = document.createElement('div');
      row.className = 'sub';
          row.dataset.index = String(i);
      const nm = document.createElement('span');
      nm.className = 'name';
      nm.textContent = sub.name;
      if (sub.person_name) {
        const badge = document.createElement('span');
        badge.className = 'badge';
        badge.textContent = sub.person_name;
        badge.style.marginInlineStart = '6px';
        nm.appendChild(document.createTextNode(' '));
        nm.appendChild(badge);
      }
      // السحب والإفلات بدل الأسهم: الترتيب الجديد بيتحفظ فورًا
      makeDraggable(row, {
        selector: '.sub',
        accept: (t) => t.parentElement === subsBox,
        onDrop: async (t) => {
          const to = Number(t.dataset.index);
          if (to === i) return;
          await subOp('reorder_sub', { account: index, from: i, to });
          renderSubs();
        },
      });
      const ren = button('تعديل', '', async () => {
        const d = dialogShell('تعديل الحساب الفرعي');
        const nm2 = field('اسم الحساب الفرعي', sub.name);
        const pf = document.createElement('div');
        pf.className = 'field';
        const pl = document.createElement('label');
        pl.textContent = 'الشخص المرتبط';
        const ps = personOptions(sub.person);
        pf.append(pl, ps);
        // الرصيد الافتتاحي: موجب = عليه (مدين لينا)، سالب = له (داين لينا)
        const of = field('رصيد افتتاحي (موجب = عليه، سالب = له)', sub.opening_text || '');
        d.box.insertBefore(nm2.wrap, d.err.nextSibling);
        d.box.insertBefore(pf, d.err.nextSibling);
        d.box.insertBefore(of.wrap, d.err.nextSibling);
        d.actions.append(
          button('إلغاء', '', closeDialog),
          button('حفظ', 'primary', async () => {
            try {
              setLists(await invoke('rename_sub', {
                account: index,
                sub: i,
                name: nm2.input.value,
              }));
              setLists(await invoke('set_sub_person', {
                account: index,
                sub: i,
                person: Number(ps.value) || null,
              }));
              setLists(await invoke('set_sub_opening', {
                account: index,
                sub: i,
                amount: of.input.value,
              }));
              setStatus('تم الحفظ');
              closeDialog();
              openAccountDialog(state.lists.accounts[index], index);
            } catch (e) {
              d.err.textContent = typeof e === 'string' ? e : e.message;
            }
          })
        );
        nm2.input.focus();
        nm2.input.select();
      });
      const del = button('حذف', 'danger', async () => {
        const ok = await confirmDialog('حذف الحساب الفرعي', 'حذف «' + sub.name + '»؟', 'حذف');
        if (!ok) return;
        await subOp('delete_sub', { account: index, sub: i });
        renderSubs();
      });
      row.append(nm, ren, del);
      subsBox.appendChild(row);
    });
    const add = document.createElement('div');
    add.className = 'subs-add';
    const input = document.createElement('input');
    input.type = 'text';
    input.placeholder = 'اسم الحساب الفرعي';
    const pick = personOptions(null);
    pick.className = 'person-pick';
    const btn = button('إضافة', '', async () => {
      const v = input.value.trim();
      if (!v) return;
      await subOp('add_sub', {
        account: index,
        name: v,
        person: Number(pick.value) || null,
      });
      input.value = '';
      pick.value = '0';
      renderSubs();
    });
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') btn.click();
    });
    add.append(pick, input, btn);
    subsBox.appendChild(add);
  };
  renderSubs();
  box.insertBefore(subsBox, err.nextSibling);

  actions.append(
    button('حفظ', 'primary', async () => {
      try {
        setLists(await invoke('rename_entry', { kind: 'accounts', index, name: name.input.value }));
        if (mainRadio.checked && !wasMain) {
          setLists(await invoke('set_main_account', { account: item.id }));
        }
        setStatus('تم الحفظ');
        closeDialog();
        render();
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    }),
    button('إلغاء', '', closeDialog),
    button('حذف الحساب', 'danger', async () => {
      const ok = await confirmDialog('حذف الحساب', 'حذف «' + item.name + '»؟', 'حذف الحساب');
      if (!ok) return;
      await remove('accounts', index);
      closeDialog();
    })
  );
  name.input.focus();
}

async function subOp(cmd, args) {
  try {
    const dto = await invoke(cmd, args);
    setLists(dto);
    // بعد نقل حركات الحساب الرئيسي للفرع الجديد البرنامج بيقول كام حركة اتنقلت
    setStatus(dto && dto.notice ? dto.notice : 'تم التحديث');
    render();
  } catch (err) {
    showError(err);
  }
}

// ====================== سلة الحذف ======================

function resetDrag() {
  state.dragging = null;
  const tr = el('trash');
  tr.classList.remove('on');
  tr.classList.remove('hot');
  tr.style.removeProperty('--tx');
  tr.style.removeProperty('--ty');
  tr.style.removeProperty('--s');
  tr.style.removeProperty('--rot');
  // أمان: أي شبح سحب فاضل من جولة سابقة يتشال (مثلاً لو الماوس طلع بره النافذة)
  document.querySelectorAll('.drag-ghost').forEach((g) => g.remove());
  document.querySelectorAll('.row.dragging, .row.drop-target').forEach((r) => {
    r.classList.remove('dragging');
    r.classList.remove('drop-target');
  });
}

// ====================== السحب بالمؤشر ======================
// WebView2 على ويندوز بيعترض أحداث HTML5 drag & drop طالما Tauri شغالة بـ dragDropEnabled،
// فالسحب هنا بيتم بأحداث الماوس مباشرة: mousedown ← mousemove (بعد 5px) ← mouseup.
let ptrJustDragged = false;

// سلة الحذف: بتبدأ في مكانها الطبيعي وبتتحرك هي كمان ناحية الماوس، لكن أبطأ منه:
// خطوة الماوس أوسع من خطوتها، فالماوس بيفضل أسرع منها والاتنين بيتقابلوا في الآخر.
const TRASH_R = 52;        // نص قطرها بالحجم الكامل
const TRASH_FAR = 440;     // أبعد مسافة بتظهر عندها بنص حجمها
const TRASH_FOLLOW = 0.45; // نسبة المسافة اللي بتتحركها ناحية الماوس
const TRASH_MAX = 150;     // أقصى مسافة تتحركها من مكانها الطبيعي (بكسل)
const TRASH_TAU = 420;     // ثابت الزمن للحركة البطيئة (ملي ثانية)

function clampNum(v, a, b) { return Math.max(a, Math.min(b, v)); }

function makeDraggable(row, opts) {
  row.classList.add('draggable-row');
  row.addEventListener('mousedown', (e) => {
    if (e.button !== 0) return;
    if (e.target.closest && e.target.closest('button, input, select, textarea')) return;
    const sx = e.clientX;
    const sy = e.clientY;
    let active = false;
    let ghost = null;
    let over = null;
    const trash = opts.trash ? el('trash') : null;
    let anchor = null;            // مكانها الطبيعي (مركزها من غير إزاحة)
    let off = { x: 0, y: 0 };     // إزاحتها الحالية
    let tgt = { x: 0, y: 0 };     // الإزاحة اللي بتتحرك ناحيتها
    let ptr = { x: 0, y: 0 };     // آخر مكان للماوس
    let reach = 0;                // أقصى مسافة وصلتها من مكانها في السحب الحالي
    let raf = 0;
    let lastT = 0;

    // حالة السلة حسب مكان المؤشر الحقيقي (clientX/clientY) مقابل دايرة السلة: مركز + نص قطر.
    // الولوع (والحذف) بس لما المؤشر نفسه يبقى جوّا الدايرة، مش لما حرف الكارت يلمسها.
    const trashState = (px, py) => {
      const cx = anchor.x + off.x;
      const cy = anchor.y + off.y;
      const dx = px - cx;
      const dy = py - cy;
      const dist = Math.hypot(dx, dy);
      const near = clampNum(1 - (dist - TRASH_R) / (TRASH_FAR - TRASH_R), 0, 1);
      const scale = 0.5 + 0.5 * near;
      const radius = TRASH_R * scale; // نص قطر الدايرة اللي مرسومة دلوقتي
      return { dx: dx, dy: dy, dist: dist, scale: scale, radius: radius, hot: dist <= radius };
    };

    // بترسم الحجم والميل والولوع حسب المسافة بينها وبين المؤشر
    const paintTrash = () => {
      if (!trash || !anchor) return;
      const st = trashState(ptr.x, ptr.y);
      trash.style.setProperty('--tx', off.x.toFixed(1) + 'px');
      trash.style.setProperty('--ty', off.y.toFixed(1) + 'px');
      trash.style.setProperty('--s', (st.hot ? st.scale * 1.06 : st.scale).toFixed(3));
      trash.style.setProperty('--rot', clampNum(st.dx / 12, -14, 14).toFixed(2) + 'deg');
      trash.classList.toggle('hot', st.hot);
    };

    // هدفها: جزء من المسافة ناحية الماوس (فالماوس بيفضل أسرع منها) فالاتنين بيتقابلوا.
    // المسافة اللي بتتحركها مبتنقصش وهي في نص السحب، فمبتتراجعش وتبعد عن المؤشر،
    // وبكده المسافة بينهم بتنقص على طول لحد ما المؤشر يدخل الدايرة.
    const aimTrash = () => {
      if (!trash || !anchor) return;
      const vx = ptr.x - anchor.x;
      const vy = ptr.y - anchor.y;
      const len = Math.hypot(vx, vy) || 1;
      const want = Math.min(TRASH_MAX, TRASH_FOLLOW * len);
      if (want > reach) reach = want;
      tgt.x = (vx / len) * reach;
      tgt.y = (vy / len) * reach;
    };

    // لحاق بطيء وناعم (easing) مستقل عن سرعة الإطارات
    const step = (t) => {
      if (!active) return;
      const dt = lastT ? Math.min(80, t - lastT) : 16;
      lastT = t;
      const k = 1 - Math.exp(-dt / TRASH_TAU);
      off.x += (tgt.x - off.x) * k;
      off.y += (tgt.y - off.y) * k;
      paintTrash();
      raf = requestAnimationFrame(step);
    };

    const stopTrash = () => {
      if (raf) cancelAnimationFrame(raf);
      raf = 0;
      lastT = 0;
    };

    const onMove = (ev) => {
      const dx = ev.clientX - sx;
      const dy = ev.clientY - sy;
      if (!active) {
        if (Math.abs(dx) < 5 && Math.abs(dy) < 5) return;
        active = true;
        document.body.classList.add('ptr-dragging');
        row.classList.add('dragging');
        ptr = { x: ev.clientX, y: ev.clientY };
        if (trash) {
          // مكانها الطبيعي: مركزها وقت بداية السحب (الإزاحة لسه صفر)
          const r = trash.getBoundingClientRect();
          anchor = { x: r.left + r.width / 2, y: r.top + r.height / 2 };
          off = { x: 0, y: 0 };
          reach = 0;
          aimTrash();
          trash.classList.add('on');
          paintTrash();
          stopTrash();
          raf = requestAnimationFrame(step);
        }
        ghost = row.cloneNode(true);
        ghost.classList.add('drag-ghost');
        ghost.style.width = row.offsetWidth + 'px';
        document.body.appendChild(ghost);
      }
      ptr = { x: ev.clientX, y: ev.clientY };
      if (ghost) {
        ghost.style.left = ev.clientX - 18 + 'px';
        ghost.style.top = ev.clientY - 16 + 'px';
      }
      const under = document.elementFromPoint(ev.clientX, ev.clientY);
      const hit = under && under.closest ? under.closest(opts.selector) : null;
      const target = hit && hit !== row && (!opts.accept || opts.accept(hit)) ? hit : null;
      if (over && over !== target) over.classList.remove('drop-target');
      over = target;
      if (over) over.classList.add('drop-target');
      if (trash) {
        aimTrash();
        paintTrash();
      }
    };

    const onUp = async (ev) => {
      document.removeEventListener('mousemove', onMove, true);
      document.removeEventListener('mouseup', onUp, true);
      if (!active) return;
      ptrJustDragged = true;
      setTimeout(() => {
        ptrJustDragged = false;
      }, 0);
      // لازم نحسب اللي تحت المؤشر قبل ما نخفي السلة، وإلا مش هنلاقيها
      const under = document.elementFromPoint(ev.clientX, ev.clientY);
      let onTrash = false;
      if (trash && anchor && trash.classList.contains('on')) {
        // نفس شرط الولوع بالظبط: المؤشر جوّا الدايرة
        onTrash = trashState(ev.clientX, ev.clientY).hot;
      }
      if (ghost) ghost.remove();
      row.classList.remove('dragging');
      document.body.classList.remove('ptr-dragging');
      if (over) over.classList.remove('drop-target');
      if (trash) {
        stopTrash();
        trash.classList.remove('on');
        trash.classList.remove('hot');
        // بترجع لمكانها الطبيعي وبتعدل وهي بتختفي
        trash.style.setProperty('--tx', '0px');
        trash.style.setProperty('--ty', '0px');
        trash.style.setProperty('--s', '0.5');
        trash.style.setProperty('--rot', '0deg');
        off = { x: 0, y: 0 };
        tgt = { x: 0, y: 0 };
      }
      if (onTrash) {
        await opts.onTrash();
        return;
      }
      const hit = under && under.closest ? under.closest(opts.selector) : null;
      if (hit && hit !== row && (!opts.accept || opts.accept(hit))) await opts.onDrop(hit);
    };

    document.addEventListener('mousemove', onMove, true);
    document.addEventListener('mouseup', onUp, true);
  });
}

// لو النافذة فقدت التركيز في نص سحب، ننضّف السحب والشبح
window.addEventListener('blur', () => resetDrag());

// الإغلاق بالضغط على الخلفية: بنفتكر مكان بداية الضغط، ونقفل بس لو الضغط
// بدأ على الخلفية نفسها. من غير كده، أي سحب لتحديد نص بيبدأ جوّه الصندوق
// وينتهي برّه بيتحسب ضغطة على الخلفية (المتصفح بيبلّغ الضغطة على أقرب أب
// مشترك بين بداية الضغط ونهايته) فالنافذة كانت بتقفل في نص التحديد.
let backdropPressStarted = false;
el('backdrop').addEventListener('mousedown', (e) => {
  backdropPressStarted = e.target === el('backdrop');
});
el('backdrop').addEventListener('click', (e) => {
  if (e.target === el('backdrop') && backdropPressStarted) closeDialog();
  backdropPressStarted = false;
});

// ====================== التراجع العام ======================

// زر السهم في المينو: بيرجّع آخر حركة محفوظة، والتلميح بيقول هي إيه
async function refreshUndo() {
  const btn = el('undo');
  if (!btn) return;
  try {
    const st = await tauriInvoke('undo_state');
    btn.disabled = !st.can;
    btn.classList.toggle('is-off', !st.can);
    btn.dataset.label = st.label || '';
  } catch (e) {
    btn.disabled = true;
    btn.classList.add('is-off');
  }
}

function showUndoTip(on) {
  const tip = el('undo-tip');
  const btn = el('undo');
  if (!tip || !btn) return;
  const label = btn.dataset.label || '';
  if (!on || btn.disabled || !label) {
    tip.hidden = true;
    return;
  }
  tip.textContent = 'هترجع عن: ' + label;
  tip.hidden = false;
}

el('undo').addEventListener('mouseenter', () => showUndoTip(true));
el('undo').addEventListener('mouseleave', () => showUndoTip(false));
el('undo').addEventListener('focus', () => showUndoTip(true));
el('undo').addEventListener('blur', () => showUndoTip(false));
el('undo').addEventListener('click', async () => {
  showUndoTip(false);
  try {
    const r = await invoke('undo_run');
    if (!r.undone) {
      setStatus('لا توجد حركة ترجع');
      return;
    }
    await reloadAll();
    // بعد إعادة التحميل، عشان الرسالة ما تتمسحش
    setStatus('تم التراجع عن: ' + r.undone);
  } catch (e) {
    showError(e);
  }
});

// ====================== نسخة احتياطية / استعادة ======================

async function reloadAll() {
  await refresh();
  const active = document.querySelector('.tab.active');
  if (!active || active.dataset.tab === undefined) return;
  const n = Number(active.dataset.tab);
  // شاشة الفاتورة: نعرض نفس الفاتورة اللي كانت مفتوحة، مش ننط لآخر فاتورة
  // (بعد التراجع كان الشاشة تنط لمسودة فاضية والمستخدم يفتكر إن اللي حصل ضاع)
  if ((n === 1 || n === 4) && typeof freshLists === 'function') {
    await freshLists();
    if (typeof fillHeaderSelects === 'function') fillHeaderSelects();
    const v = await invoke('inv_view');
    if (typeof invState === 'object' && invState) invState.kind = v.kind;
    if (typeof renderInvoice === 'function') renderInvoice(v);
    return;
  }
  await showTab(n);
}

el('db-export').addEventListener('click', async () => {
  try {
    const msg = await invoke('db_export');
    setStatus(msg || '');
  } catch (e) {
    showError(e);
  }
});

el('db-import').addEventListener('click', async () => {
  try {
    const msg = await invoke('db_import');
    if (msg) {
      await reloadAll();
      setStatus(msg);
    }
  } catch (e) {
    showError(e);
  }
});


el('settings').addEventListener('click', () => openSettings());

// ====================== الكليك اليمين وتحديد النص ======================
// الكليك اليمين بيظهر بس جوه الحقول اللي بتتقبل كتابة (زي خانة النص).
// أي حتة تانية في البرنامج: مفيش قائمة، ومفيش تحديد نص.

const TEXT_INPUT_TYPES = [
  'text', 'number', 'search', 'tel', 'url', 'email',
  'password', 'date', 'time', 'datetime-local', 'month', 'week',
];

function isEditableTarget(target) {
  if (!target || target.nodeType !== 1) return false;
  if (target.isContentEditable) return true;
  const tag = target.tagName;
  if (tag === 'TEXTAREA') return true;
  if (tag === 'INPUT') {
    const type = (target.getAttribute('type') || 'text').toLowerCase();
    return TEXT_INPUT_TYPES.indexOf(type) >= 0;
  }
  return false;
}

document.addEventListener('contextmenu', (e) => {
  if (isEditableTarget(e.target)) return; // الحقل: نسيب القائمة تظهر
  e.preventDefault();
});


refresh();

// لو النسخة الاحتياطية اليومية فشلت، نقولها في شريط الحالة بدل ما يفتكر إن فيه نسخ
invoke('backup_status')
  .then((b) => {
    if (b && b.error) setStatus('فشلت النسخة الاحتياطية اليومية: ' + b.error, true);
  })
  .catch(() => {});


// ====================== تقويم خانات التاريخ ======================
// الخانة نفسها بتفضل نص dd/mm/yyyy (كتابة يدوية وأرقام عربية)، وزر التقويم جنبها
// بيفتح منتقي التاريخ الأصلي في ويندوز، واللي يتختار بيتكتب في الخانة ويتنشر كـ change.
const DP_ICON =
  '<svg viewBox="0 0 16 16" width="13" height="13" aria-hidden="true">' +
  '<rect x="2.2" y="3.2" width="11.6" height="10.6" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.3"/>' +
  '<path d="M2.2 6.4h11.6M5.4 1.8v2.4M10.6 1.8v2.4" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>' +
  '</svg>';

let dpHidden = null;
let dpTarget = null;

function dpTodayIso() {
  const t = new Date();
  return t.getFullYear() + '-' + String(t.getMonth() + 1).padStart(2, '0') + '-' + String(t.getDate()).padStart(2, '0');
}

function dpEnsure() {
  if (dpHidden) return dpHidden;
  dpHidden = document.createElement('input');
  dpHidden.type = 'date';
  dpHidden.className = 'dp-hidden';
  dpHidden.tabIndex = -1;
  dpHidden.setAttribute('aria-hidden', 'true');
  dpHidden.addEventListener('change', () => {
    const iso = dpHidden.value;
    const target = dpTarget;
    if (!iso || !target) return;
    target.value = isoToDmy(iso);
    target.dataset.iso = iso;
    target.classList.remove('bad');
    target.dispatchEvent(new Event('change', { bubbles: true }));
  });
  document.body.appendChild(dpHidden);
  return dpHidden;
}

function dpOpen(input) {
  const hid = dpEnsure();
  dpTarget = input;
  const iso = isoOf(input);
  hid.value = iso || dpTodayIso();
  // الحدود بتتقرا من الخانة نفسها (من/إلى) فالمنتقي يعطّل الأيام اللي برّه المدى
  hid.min = input.dataset.minIso || '';
  hid.max = input.dataset.maxIso || '';
  // بنحط الحقل المخفي على مستطيل زرار التقويم نفسه، فالمنتقي يفتح عنده
  const anchor = input.dpBtn || input;
  const r = anchor.getBoundingClientRect();
  hid.style.left = Math.round(r.left) + 'px';
  hid.style.top = Math.round(r.top) + 'px';
  hid.style.width = Math.max(1, Math.round(r.width)) + 'px';
  hid.style.height = Math.max(1, Math.round(r.height)) + 'px';
  void hid.offsetWidth; // نقرا المقاس بعد التحريك، عشان المتصفح يحسب المكان الجديد قبل ما يفتح
  if (typeof hid.showPicker === 'function') {
    try {
      hid.showPicker();
      return;
    } catch (_) {
      /* لو المتصفح رفض، بنكمل بالطريقة التانية */
    }
  }
  hid.focus();
  hid.click();
}

// بيركّب زر التقويم على خانة تاريخ موجودة
function attachDatePicker(input) {
  if (!input || input.dataset.dp === '1') return;
  input.dataset.dp = '1';
  const wrap = document.createElement('span');
  wrap.className = 'dp-wrap';
  if (input.parentNode) {
    input.parentNode.insertBefore(wrap, input);
    wrap.appendChild(input);
  }
  const btn = document.createElement('button');
  btn.type = 'button';
  btn.className = 'dp-btn';
  btn.tabIndex = -1;
  btn.title = 'اختر من التقويم';
  btn.setAttribute('aria-label', 'اختر من التقويم');
  btn.innerHTML = DP_ICON;
  btn.addEventListener('mousedown', (ev) => ev.preventDefault());
  btn.addEventListener('click', (ev) => {
    ev.preventDefault();
    ev.stopPropagation();
    dpOpen(input);
  });
  input.dpBtn = btn;
  wrap.appendChild(btn);
}

// كل خانات التاريخ في الشاشات الثابتة
document.querySelectorAll('input[placeholder="يوم/شهر/سنة"]').forEach(attachDatePicker);

// ====================== إصدار البرنامج ======================
// الرقم بييجي من البناء نفسه (tauri.conf.json) عن طريق أمر app_version،
// مش رقم مكتوب في الواجهة، عشان يفضل مطابق للإصدار اللي اتنشر.
let APP_VERSION = '';
async function loadAppVersion() {
  try {
    APP_VERSION = String(await invoke('app_version'));
  } catch (e) {
    APP_VERSION = '';
  }
  const tag = el('app-version');
  if (tag) tag.textContent = APP_VERSION ? 'الإصدار ' + APP_VERSION : '';
  return APP_VERSION;
}
loadAppVersion();

// الخط الأخضر: أول ما الشاشة تفتح، وعند أي تغيير في حجم النافذة
window.addEventListener('load', () => {
  if (typeof syncTabInk === 'function') syncTabInk(false);
  if (typeof bindTabInk === 'function') bindTabInk();
});
window.addEventListener('resize', () => {
  if (typeof tabInkTo !== 'function') return;
  // لو الماوس على تاب وقت تغيير الحجم، المؤشر يفضل عليه؛ غير كده يرجع للتاب المفتوح
  const hovered = document.querySelector('.tabs .tab:hover');
  tabInkTo(hovered || document.querySelector('.tabs .tab.active'), false);
});
