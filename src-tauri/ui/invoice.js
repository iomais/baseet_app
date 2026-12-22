// سهل — التبويب الثاني: فاتورة الشراء (ونفس الشاشة بتخدم فاتورة البيع لاحقًا).
// كل الحسابات والحفظ في sahl_core عبر أوامر Tauri؛ الملف ده عرض وتفاعل فقط.

const invState = { view: null, lists: null, kind: 0 };

function fmtQty(x) {
  const n = Number(x || 0);
  const s = Math.abs(n).toFixed(3).replace(/\.?0+$/, '');
  return (n < 0 ? '-' : '') + s;
}

function noneOption(text) {
  const o = document.createElement('option');
  o.value = '0';
  o.textContent = text;
  return o;
}

// ====================== قوائم الاختيار ======================

// الحساب الفرعي بيظهر تاجات (زي تبويب الحسابات) لما الحساب الرئيسي عنده فروع
function invSubs() {
  const accId = Number(el('inv-account').value);
  const acc = (invState.lists.accounts || []).find((a) => a.id === accId);
  return (acc ? acc.subs : []) || [];
}

// الحساب الرئيسي عنده فروع والفرع مش مختار
function subRequired() {
  return invSubs().length > 0 && Number(el('inv-sub').value || 0) === 0;
}

function fillSubs() {
  const subs = invSubs();
  const hidden = el('inv-sub');
  const wrap = el('inv-chips');
  const bar = el('inv-sub-bar');
  if (!hidden || !wrap) return;
  wrap.textContent = '';
  if (bar) bar.hidden = subs.length === 0;
  const cur = Number(hidden.value || 0);
  if (!subs.some((s) => s.id === cur)) hidden.value = '0';
  subs.forEach((s) => {
    const on = Number(hidden.value) === s.id;
    const chip = document.createElement('button');
    chip.type = 'button';
    chip.className = 'tag-chip' + (on ? ' on' : '');
    chip.title = on ? 'الحساب الفرعي المختار' : 'اضغط لاختيار الحساب الفرعي';
    const name = document.createElement('span');
    name.className = 'tag-name';
    name.textContent = s.name;
    const sign = document.createElement('span');
    sign.className = 'sign';
    sign.innerHTML = chipSignSvg(on);
    chip.appendChild(name);
    chip.appendChild(sign);
    chip.addEventListener('click', () => {
      if (Number(hidden.value) === s.id) return;
      hidden.value = String(s.id);
      fillSubs();
      updateSaveState();
    });
    wrap.appendChild(chip);
  });
}

function fillHeaderSelects() {
  const L = invState.lists;
  const acc = el('inv-account');
  const tr = el('inv-treasury');
  const pick = el('add-pick');
  acc.textContent = '';
  tr.textContent = '';
  pick.textContent = '';

  acc.appendChild(noneOption('— اختر الحساب —'));
  (L.accounts || []).forEach((a) => {
    const o = document.createElement('option');
    o.value = String(a.id);
    o.textContent = a.name;
    acc.appendChild(o);
  });

  tr.appendChild(noneOption('— اختر الخزينة —'));
  (L.treasuries || []).forEach((t) => {
    const o = document.createElement('option');
    o.value = String(t.id);
    o.textContent = t.name;
    tr.appendChild(o);
  });

  pick.appendChild(noneOption('— اختر الصنف —'));
  (L.items || []).forEach((i) => {
    const o = document.createElement('option');
    o.value = String(i.id);
    o.textContent = (i.index + 1) + ' — ' + i.name + (i.service ? ' (خدمي)' : '');
    pick.appendChild(o);
  });
}

// ====================== عرض الفاتورة ======================

// تلميح الملاحظات: نص جاهز من بنود الفاتورة، بيتعرض باهت ومش بيتحفظ لوحده.
// بيتثبت قيمة بس لو المستخدم دوس Tab وهو في الخانة.
async function refreshNotesHint() {
  const notes = el('inv-notes');
  if (!notes || notes.value.trim()) {
    if (notes) notes.placeholder = '';
    return;
  }
  try {
    const hint = await invoke('inv_note_hint');
    if (!notes.value.trim()) notes.placeholder = hint || '';
  } catch (e) {
    // التلميح مش ضروري — لو فشل بنكمل من غيره
  }
}

function renderInvoice(v) {
  invState.view = v;
  const banner = el('mode-banner');
  if (banner) {
    banner.textContent = v.saved ? 'وضع التعديل' : 'وضع الإدخال';
    // وضع التعديل بلون كريمي مميّز زي النسخة القديمة، ووضع الإدخال بيفضل أخضر
    banner.classList.toggle('is-edit', !!v.saved);
  }
  el('inv-no').value = String(v.no);
  setDateField('inv-date', v.date);
  el('inv-account').value = v.account ? String(v.account) : '0';
  el('inv-sub').value = v.sub ? String(v.sub) : '0';
  fillSubs();
  el('inv-treasury').value = v.treasury ? String(v.treasury) : '0';
  setCredit(!!v.credit);
  el('inv-notes').value = v.notes || '';
  el('inv-pos').textContent = v.count ? v.pos + ' / ' + v.count : '—';
  el('inv-total').textContent = v.total_text || '0';
  updateSaveState();
  refreshNotesHint();

  const body = el('inv-lines');
  body.textContent = '';
  v.lines.forEach((l) => {
    const tr = document.createElement('tr');
    tr.className = 'line';
    const cells = [
      String(l.row + 1),
      l.name,
      l.qty_text,
      l.price_text,
      l.total_text,
      l.service ? '—' : fmtQty(l.stock),
    ];
    cells.forEach((text, i) => {
      const td = document.createElement('td');
      td.textContent = text;
      if (i === 1) td.className = 'c-item';
      if (i >= 2) td.className = 'c-num';
      tr.appendChild(td);
    });
    // زي الخزينة والحسابات وحركة المخزن بالظبط: نقرة تحدد الخانة، ونقرتان تفتحان التعديل
    tr.title = 'نقرة تحدد الخانة • نقرتان تفتحان السطر';
    tr.addEventListener('click', (ev) => {
      const td = ev.target && ev.target.closest ? ev.target.closest('td') : null;
      if (!td) return;
      body.querySelectorAll('td.picked').forEach((x) => x.classList.remove('picked'));
      body.querySelectorAll('tr.sel-row').forEach((x) => x.classList.remove('sel-row'));
      td.classList.add('picked');
      tr.classList.add('sel-row');
    });
    tr.addEventListener('dblclick', (ev) => {
      const td = ev.target && ev.target.closest ? ev.target.closest('td') : null;
      const cell = td ? Array.prototype.indexOf.call(tr.children, td) : -1;
      openLineDialog(l, cell);
    });
    body.appendChild(tr);
  });
  // رسالة «لا توجد أصناف» مش بتاخد مكان السطور: الفاتورة الفاضية بتفضل فيها نفس
  // السطور الفاضية زي أي فاتورة، والتلميح مكانه شريط الحالة تحت.
  el('inv-empty').hidden = true;
  paintFillerRows();
}

// ====================== سطور فاضية للعرض ======================
// المساحة الفاضية تحت أصناف الفاتورة بتتملى بسطور وهمية زي الأكسيل، بألوان متبادلة،
// عشان يبان إن المكان ده محجوز لأسماء الأصناف. السطور دي للعرض بس:
// مش inputs، مش بتتحفظ، ومش داخلة في أي حساب.
// ارتفاع السطر واحد في كل جداول البرنامج (٣٧ بكسل، مقيس من الخزينة والحسابات وحركة المخزن
// ومكتوب مرة واحدة في styles.css باسم --row-h).
// الجدول بيقف عند آخر سطر كامل (مش في نص سطر ولا ربعه)، وأي مساحة باقية بعد السطور
// الكاملة بتروح لخانة الملاحظات كلها — مفيش مساحة تضيع تحت.
function paintFillerRows() {
  const body = el('inv-lines');
  if (!body) return;
  const wrap = body.closest ? body.closest('.inv-body') : null;
  if (!wrap) return;
  body.querySelectorAll('tr.filler').forEach((tr) => tr.remove());
  const real = body.querySelectorAll('tr.line');
  const notes = wrap.parentElement ? wrap.parentElement.querySelector('.inv-notes') : null;
  const notesInput = el('inv-notes');

  // بنقيس على الوضع الطبيعي: الجدول متمدد والملاحظات بارتفاعها الأصلي
  if (notesInput) notesInput.style.height = '';
  if (notes) notes.style.flex = '0 0 auto';
  wrap.style.flex = '1 1 auto';
  wrap.style.height = 'auto';
  const avail = wrap.clientHeight;
  const inputNatural = notesInput ? notesInput.getBoundingClientRect().height : 0;
  // ارتفاع السطر: من متغيّر التنسيق المشترك، ولو مش متاح بنقيسه من أول سطر حقيقي
  const rowH = sharedRowHeight() || (real.length ? real[0].getBoundingClientRect().height : 37);
  if (!(rowH > 0) || avail <= 0) return;

  const head = wrap.querySelector('thead');
  const headH = head ? head.getBoundingClientRect().height : 0;
  const border = Math.max(0, wrap.getBoundingClientRect().height - wrap.clientHeight);
  const room = avail - border - headH;
  // نفس عدد السطور في أي فاتورة، حتى لو فاضية
  const fit = Math.max(1, Math.floor(room / rowH));

  // الجدول بيقف عند آخر سطر كامل
  wrap.style.flex = '0 0 auto';
  wrap.style.height = Math.round(headH + fit * rowH + border) + 'px';
  // الترويسة ثابتة فوق، فالسطور بتتسنّب على بدايتها وقت التمرير بدل ما تتقصّ في نصها
  wrap.style.scrollPaddingTop = headH + 'px';

  // أي مساحة باقية بعد السطور الكاملة بتروح لخانة الملاحظات (مش فراغ تحت الجدول)
  const spare = Math.max(0, room - fit * rowH);
  if (notesInput && spare >= 1) notesInput.style.height = Math.floor(inputNatural + spare) + 'px';

  const want = Math.max(0, fit - real.length);
  for (let i = 0; i < want; i++) {
    const tr = document.createElement('tr');
    // نفس تبادل ألوان السطور الحقيقية (بيجي من nth-child في نفس الـ tbody)
    tr.className = 'filler';
    tr.style.height = rowH + 'px';
    const td = document.createElement('td');
    td.colSpan = 6;
    tr.appendChild(td);
    body.appendChild(tr);
  }

  // ضبط أخير بالقياس: حد السطر الأخير الكامل يبقى هو بالظبط حد الجدول الداخلي،
  // فما يبانش شريط من السطر اللي بعده ولا يتقصّ من السطر الأخير (الفروق بتبقى بكسر البكسل)
  const rowsNow = body.querySelectorAll('tr');
  const lastFit = rowsNow[fit - 1];
  if (lastFit) {
    const borderBottom = border - wrap.clientTop;
    const innerBottom = wrap.getBoundingClientRect().bottom - borderBottom;
    const fix = Math.round((lastFit.getBoundingClientRect().bottom - innerBottom) * 10) / 10;
    if (Math.abs(fix) >= 0.5) {
      wrap.style.height = wrap.getBoundingClientRect().height + fix + 'px';
    }
  }
}

// ارتفاع السطر المشترك من styles.css (--row-h) — رقم واحد لكل الجداول
function sharedRowHeight() {
  const v = getComputedStyle(document.documentElement).getPropertyValue('--row-h');
  const n = parseFloat(String(v || '').trim());
  return n > 0 ? n : 0;
}

// لو النافذة اتغيّرت أو المساحة حوالين الجدول اتغيّرت، السطور بتتظبط من جديد
let fillerTimer = null;
function refitGrid() {
  if (fillerTimer) clearTimeout(fillerTimer);
  fillerTimer = setTimeout(() => {
    const inv = el('view-invoice');
    if (inv && !inv.hidden) paintFillerRows();
  }, 120);
}
window.addEventListener('resize', refitGrid);
// مراقبة المساحة المتاحة نفسها (مش الجدول) عشان مايحصلش لفّة لا نهائية
const invBodyEl = document.querySelector('#view-invoice .inv-body');
if (invBodyEl && invBodyEl.parentElement && typeof ResizeObserver !== 'undefined') {
  new ResizeObserver(refitGrid).observe(invBodyEl.parentElement);
}

// ====================== الترويسة ======================

// نقدي / آجل: الآجل مش بيحرّك الخزينة، فخانة الخزينة بتتعطل (والشرح في tooltip على «آجل»)
function setCredit(on) {
  document.querySelectorAll('input[name="inv-credit"]').forEach((r) => {
    r.checked = r.value === (on ? 'credit' : 'cash');
  });
  const tr = el('inv-treasury');
  if (tr) tr.disabled = !!on;
}

function creditOn() {
  const r = document.querySelector('input[name="inv-credit"]:checked');
  return !!r && r.value === 'credit';
}

// فيه تغيير في الترويسة على الشاشة لسه متحفظش؟ (الملاحظات/التاريخ/الحساب/الخزينة/طريقة الدفع)
function headerChanged() {
  const v = invState.view;
  if (!v) return false;
  return (
    getDateField('inv-date') !== (v.date || '') ||
    Number(el('inv-account').value) !== (v.account || 0) ||
    Number(el('inv-sub').value) !== (v.sub || 0) ||
    Number(el('inv-treasury').value) !== (v.treasury || 0) ||
    el('inv-notes').value !== (v.notes || '') ||
    creditOn() !== !!v.credit
  );
}

// زرار الحفظ شغال طول ما فيه تعديلات (سطور أو ترويسة) لسه متحفظتش
function updateSaveState() {
  const v = invState.view;
  if (!v) return;
  // الشيب ظاهر دايمًا: في فاتورة جديدة لسه ما اتحفظتش بيقول «غير محفوظة»
  const dirty = !v.saved || !!v.dirty || headerChanged();
  const pill = el('inv-saved');
  // النص والحجم والمكان ثابتين في الحالتين: «محفوظة» أخضر، و«غير محفوظة» بني زي شيب وضع التعديل
  pill.textContent = dirty ? 'غير محفوظة' : 'محفوظة';
  pill.classList.toggle('is-dirty', !!dirty);
  el('inv-save').disabled = v.lines.length === 0 || subRequired() || (v.saved && !dirty);
  // في فاتورة جديدة الزرار الشمال «تفريغ الحقول»، وفي المحفوظة «حذف الفاتورة»
  const clearBtn = el('inv-clear');
  if (clearBtn) clearBtn.hidden = !!v.saved;
  el('inv-delete').hidden = !v.saved;
}

// ====================== إضافة صنف ======================

async function pickItem(id) {
  el('add-pick').value = String(id);
  if (!id) {
    el('add-code').value = '';
    return;
  }
  try {
    const kind = invState.view ? invState.view.kind : 0;
    const info = await invoke('item_info', { item: id, kind });
    if (!info) return;
    el('add-code').value = String(info.code);
    // خانة السعر بتتعبى لوحدها بآخر سعر للصنف من نفس نوع الفاتورة:
    // في الشراء آخر سعر شراء، وفي البيع آخر سعر بيع. الصنف الخدمي ما بيتعباش،
    // والقيمة اللي المستخدم كتبها بنفسه بتفضل زي ما هي.
    if (!info.service && info.last_price != null) {
      const priceField = el('add-price');
      if (!priceField.value.trim()) priceField.value = info.price_text || '';
    }
    setStatus(
      info.name + (info.service ? ' — صنف خدمي' : ' — المتاح في المخزن: ' + fmtQty(info.available))
    );
  } catch (e) {
    showError(e);
  }
}

async function addLine() {
  const id = Number(el('add-pick').value);
  if (!id) {
    setStatus('اختر الصنف أولًا (اكتب الكود أو اختره من القائمة)', true);
    el('add-code').focus();
    return;
  }
  const qty = el('add-qty').value.trim();
  const price = el('add-price').value.trim();
  if (!qty) {
    setStatus('اكتب الكمية', true);
    el('add-qty').focus();
    return;
  }
  try {
    const v = await invoke('inv_add_line', { item: id, qty, price });
    renderInvoice(v);
    el('add-qty').value = '';
    el('add-price').value = '';
    el('add-code').value = '';
    el('add-pick').value = '0';
    setStatus('تمت إضافة الصنف');
    el('add-code').focus();
  } catch (e) {
    showError(e);
  }
}

// الكود اللي بيكتبه: 1 = أول صنف في القائمة
async function codeTyped() {
  const code = Number(el('add-code').value.trim());
  if (!code) return;
  const item = (invState.lists.items || []).find((i) => i.index === code - 1);
  if (!item) {
    setStatus('لا يوجد صنف بهذا الكود', true);
    return;
  }
  if (String(el('add-pick').value) !== String(item.id)) await pickItem(item.id);
}

// ====================== نافذة تعديل صنف ======================

function openLineDialog(l, cell) {
  const { box, err, actions } = dialogShell('تعديل الصنف: ' + l.name);
  const qty = field('الكمية', l.qty_text);
  const price = field('السعر', l.price_text);
  const note = document.createElement('div');
  note.className = 'dialog-note';
  note.textContent = l.service ? 'صنف خدمي (لا يُحسب في المخزون)' : 'المخزون الحالي: ' + fmtQty(l.stock);
  const frag = document.createDocumentFragment();
  frag.append(qty.wrap, price.wrap, note);
  box.insertBefore(frag, err.nextSibling);

  actions.append(
    button('حذف الصنف', 'danger', async () => {
      try {
        renderInvoice(await invoke('inv_delete_line', { row: l.row }));
        closeDialog();
        setStatus('تم الحذف');
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    }),
    button('إلغاء', '', closeDialog),
    button('حفظ', 'primary', async () => {
      try {
        renderInvoice(
          await invoke('inv_edit_line', { row: l.row, qty: qty.input.value, price: price.input.value })
        );
        closeDialog();
        setStatus('تم التعديل');
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    })
  );
  // 2 = خلية الكمية، 3 = خلية السعر: نركّز على الحقل اللي اتضغط ونحدد قيمته كلها
  const target = cell === 3 ? price.input : qty.input;
  target.focus();
  target.select();
}

// ====================== أزرار الفاتورة ======================

// الحفظ طلب واحد: النوع والتاريخ والحساب والخزينة والملاحظات والسطور مع بعض
async function invSave() {
  if (subRequired()) {
    showError('اختر الحساب الفرعي أولًا — هذا الحساب الرئيسي له فروع');
    return;
  }
  const v = invState.view;
  if (!v) return;
  const invoice = {
    no: v.no,
    kind: v.kind,
    date: getDateField('inv-date'),
    account: Number(el('inv-account').value),
    sub: Number(el('inv-sub').value),
    treasury: Number(el('inv-treasury').value),
    notes: el('inv-notes').value,
    credit: creditOn(),
    lines: (v.lines || []).map((l) => ({ item: l.item, qty: l.qty, price: l.price })),
  };
  try {
    renderInvoice(await invoke('inv_save', { invoice }));
    setStatus('تم حفظ الفاتورة');
  } catch (e) {
    showError(e);
  }
}

// «تفريغ الحقول»: بيفضي السطور والملاحظات ويرجّع الترويسة للافتراضي (فاتورة جديدة بس)
async function invClear() {
  const v = invState.view;
  if (!v || v.saved) return;
  try {
    renderInvoice(await invoke('inv_clear'));
    setStatus('تم تفريغ الحقول');
  } catch (e) {
    showError(e);
  }
}

async function invDelete() {
  const v = invState.view;
  if (!v) return;
  const ok = await confirmDialog(
    'حذف الفاتورة',
    'حذف الفاتورة رقم ' + v.no + '؟ ستُحذف حركتها من الخزينة أيضاً، ولا يمكن الرجوع بعد الحذف.',
    'حذف الفاتورة'
  );
  if (!ok) return;
  try {
    renderInvoice(await invoke('inv_delete'));
    setStatus('تم الحذف');
  } catch (e) {
    showDeleteError(e);
  }
}

async function invGo(dir) {
  // تعديلات مش محفوظة بترجع لما نتنقل لفاتورة تانية — بنقولها له بدل ما تختفي في صمت
  const wasDirty = !!invState.view && (!!invState.view.dirty || headerChanged());
  try {
    renderInvoice(await invoke('inv_go', { dir }));
    setStatus(wasDirty ? 'أُعيدت التعديلات غير المحفوظة — الفاتورة كما هي في قاعدة البيانات' : '');
  } catch (e) {
    showError(e);
  }
}

// ====================== التبويبات ======================

async function openInvoice(kind) {
  try {
    await freshLists(); // حسابات وأصناف محدّثة كل مرة التبويب يفتح
    fillHeaderSelects();
    const v = await invoke('inv_switch_kind', { kind });
    invState.kind = kind;
    renderInvoice(v);
  } catch (e) {
    showError(e);
  }
}

// فتح فاتورة محددة (من كشف الخزينة) في تبويب الشراء أو البيع
async function openInvoiceAt(pos) {
  try {
    await freshLists(); // مش بنعتمد على نسخة قديمة في الذاكرة
    const v = await invoke('inv_seek', { pos });
    invState.kind = v.kind;
    fillHeaderSelects();
    renderInvoice(v);
    const tabNo = v.kind === 1 ? 4 : 1;
    document.querySelectorAll('.tab').forEach((b) => {
      if (b.dataset.tab !== undefined) b.classList.toggle('active', b.dataset.tab === String(tabNo));
    });
    el('columns').hidden = true;
    el('view-invoice').hidden = false;
    el('view-treasury').hidden = true;
    el('view-stock').hidden = true;
    el('view-recon').hidden = true;
    el('view-accounts').hidden = true;
    el('hint').textContent =
      'اضغط على أي صنف في الجدول لتعديل كميته أو سعره • الكود = ترتيب الصنف في تبويب الأصناف';
    setStatus('تم فتح الفاتورة رقم ' + v.no);
  } catch (e) {
    showError(e);
  }
}

async function showTab(n) {
  const isInvoice = n === 1 || n === 4;
  document.querySelectorAll('.tab').forEach((b) => {
    if (b.dataset.tab !== undefined) b.classList.toggle('active', b.dataset.tab === String(n));
  });
  // الخط الأخضر بيتزحلق للتاب الجديد بدل ما يقفز
  if (typeof syncTabInk === 'function') syncTabInk(true);
  el('columns').hidden = n !== 0;
  el('view-invoice').hidden = !isInvoice;
  el('view-treasury').hidden = n !== 2;
  el('view-stock').hidden = n !== 3;
  el('view-recon').hidden = n !== 5;
  el('view-accounts').hidden = n !== 6;
  const viewerNow = typeof VIEWER !== 'undefined' && VIEWER;
  el('hint').textContent = viewerNow
    ? 'حساب عرض — الشاشات للقراءة فقط'
    : isInvoice
    ? 'اضغط على أي صنف في الجدول لتعديل كميته أو سعره • الكود = ترتيب الصنف في تبويب الأصناف'
    : n === 2
      ? 'اختر الخزينة والفترة • «كل الخزائن» يجمع حركات كل الخزائن المسجلة'
      : n === 3
        ? 'اختر الفترة: الرصيد السابق + المشتريات − المبيعات = الرصيد الحالي (من الفواتير المحفوظة)'
        : n === 5
          ? 'حدد الحسابات التي تدخل في المطابقة • اكتب البنوك والنقدية الفعلية • يجب أن يكون الصافي صفرًا'
          : n === 6
            ? 'اختر الحساب الرئيسي من القائمة • اضغط على وسم الحساب الفرعي لفتح كشفه • «سداد» و«تحصيل» يسجلان الحركة من وإلى الخزينة'
            : 'اسحب العنصر لتغيير ترتيبه أو إلى السلة لحذفه • اضغط على صنف أو حساب أو شخص لتعديله';
  setStatus('');
  if (isInvoice) {
    await openInvoice(n === 4 ? 1 : 0);
    // أول ما تفتح شاشة الفاتورة: التركيز على خانة الكود
    const code = el('add-code');
    if (code) {
      code.focus();
      if (code.select) code.select();
    }
  }
  if (n === 2) await openTreasury();
  if (n === 3) await openStock();
  if (n === 5) await openRecon();
  if (n === 6) await openAccounts();
}

// ====================== الربط ======================

document.querySelectorAll('.tab').forEach((b) => {
  b.addEventListener('click', () => {
    if (b.disabled || b.dataset.tab === undefined) return;
    showTab(Number(b.dataset.tab));
  });
});

// كل خانات الترويسة بتتغير على الشاشة بس؛ الحفظ بياخدها كلها مرة واحدة
el('inv-account').addEventListener('change', () => {
  fillSubs();
  updateSaveState();
});
['inv-sub', 'inv-treasury'].forEach((id) => el(id).addEventListener('change', updateSaveState));
document.querySelectorAll('input[name="inv-credit"]').forEach((r) =>
  r.addEventListener('change', () => {
    setCredit(creditOn());
    updateSaveState();
  })
);
bindDateField('inv-date', updateSaveState);
// أول ما يكتب بإيده، التلميح بيتشال واللي كتبه هو اللي بيتحفظ
el('inv-notes').addEventListener('input', () => {
  el('inv-notes').placeholder = '';
  updateSaveState();
});
el('inv-notes').addEventListener('change', updateSaveState);

el('add-pick').addEventListener('change', () => pickItem(Number(el('add-pick').value)));
el('add-code').addEventListener('input', codeTyped);

// Shift+Enter مش بينط للملاحظات: بيفتح خانة الحساب، وأول ما الحساب يتغيّر فعليًا
// (بالكيبورد أو بالماوس) التركيز بيروح للملاحظات لوحده، وEnter هناك بيحفظ الفاتورة.
//
// الخيار ما بيتلغيش على blur: قائمة الاختيار نفسها بتاخد التركيز، فـblur بييجي قبل
// change ويلغي الخيار قبل ما ننقل التركيز — وده اللي كان بيخلي الماوس ما ينقلش.
// بنلغي الخيار بس لما التركيز يروح لحقل تاني غير الحساب والملاحظات.
let accountThenNotes = false;
function toAccount(e) {
  if (e.key !== 'Enter' || !e.shiftKey) return false;
  e.preventDefault();
  const acc = el('inv-account');
  accountThenNotes = true;
  acc.focus();
  // فتح القائمة نفسها لو المتصفح بيدعمها (WebView2 بيدعمها)
  try {
    if (typeof acc.showPicker === 'function') acc.showPicker();
  } catch (err) {
    // مفيش مشكلة: التركيز لوحده كفاية، والقائمة بتتفتح بالمسافة أو بالضغط
  }
  return true;
}
// النقل مش بيحصل مرة واحدة: قائمة الاختيار الأصلية بتقفل بعد change، والمتصفح
// بيرجّع التركيز لخانة الحساب في اللحظة دي، فمحاولة واحدة كانت بتضيع. بنفضل
// نحاول لحد ما الملاحظات تمسك التركيز فعلًا، وبنسكت أول ما المستخدم يروح لحقل تاني.
function accountToNotes() {
  if (!accountThenNotes) return;
  accountThenNotes = false;
  const notes = el('inv-notes');
  const account = el('inv-account');
  let stop = false;
  // أي ضغطة أو لمسة من المستخدم بعد كده معناها إنه اختار حتة تانية بنفسه: بنبطّل المطاردة
  const cancel = () => {
    stop = true;
  };
  document.addEventListener('pointerdown', cancel, true);
  document.addEventListener('keydown', cancel, true);
  const cleanup = () => {
    document.removeEventListener('pointerdown', cancel, true);
    document.removeEventListener('keydown', cancel, true);
  };
  const started = Date.now();
  const tick = () => {
    // قائمة الاختيار الأصلية بتقفل بعد change وترجّع التركيز لخانة الحساب،
    // فبنفضل نحط التركيز على الملاحظات لحد ما القائمة تخلص قفلها
    if (stop || Date.now() - started > 350) {
      cleanup();
      return;
    }
    const a = document.activeElement;
    if (a !== notes) {
      const tag = ((a && a.tagName) || '').toLowerCase();
      const movedByUser = a && a !== account && (tag === 'input' || tag === 'select' || tag === 'textarea');
      if (movedByUser) {
        cleanup();
        return;
      }
      notes.focus();
    }
    setTimeout(tick, 40);
  };
  setTimeout(tick, 0);
}
el('inv-account').addEventListener('change', accountToNotes);
// بعض الحالات بتطلع input من غير change (اختيار بنفس القيمة، أو اختيار بالماوس في WebView2)
el('inv-account').addEventListener('input', accountToNotes);
// Enter على الحساب نفسه (قفل القائمة) بينقل للملاحظات برضه لو إحنا في التدفق ده
el('inv-account').addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && accountThenNotes) {
    e.preventDefault();
    accountToNotes();
  }
});
// الخيار بيتلغي بس لو التركيز راح لحقل إدخال تاني (مش لـbody ولا لقائمة الاختيار)
document.addEventListener('focusin', (e) => {
  const t = e.target;
  if (!t || t === el('inv-account') || t === el('inv-notes')) return;
  const tag = (t.tagName || '').toLowerCase();
  if (tag !== 'input' && tag !== 'select' && tag !== 'textarea' && tag !== 'button') return;
  accountThenNotes = false;
});

el('add-code').addEventListener('keydown', (e) => {
  if (toAccount(e)) return;
  // Tab من الكود بيروح للكمية على طول (خانة الصنف بتتظبط من الكود نفسه)
  if (e.key === 'Tab' && !e.shiftKey) {
    e.preventDefault();
    el('add-qty').focus();
    return;
  }
  if (e.key === 'Enter') {
    e.preventDefault();
    el('add-qty').focus();
  }
});
el('add-qty').addEventListener('keydown', (e) => {
  if (toAccount(e)) return;
  if (e.key === 'Enter') {
    // Enter على الكمية بينقل للسعر بس، من غير محاولة إضافة ولا رسالة خطأ
    e.preventDefault();
    const price = el('add-price');
    price.focus();
    price.select();
  }
});
el('add-price').addEventListener('keydown', (e) => {
  if (toAccount(e)) return;
  if (e.key === 'Enter') {
    e.preventDefault();
    addLine();
  }
});
// Tab في الملاحظات والتلميح ظاهر: بيتحول قيمة مكتوبة، وبعدها نكمّل للخانة اللي بعدها
el('inv-notes').addEventListener('keydown', (e) => {
  if (e.key === 'Tab' && !e.shiftKey) {
    const notes = el('inv-notes');
    if (!notes.value.trim() && notes.placeholder) {
      notes.value = notes.placeholder;
      notes.placeholder = '';
      updateSaveState();
    }
    return;
  }
  if (e.key === 'Enter') {
    e.preventDefault();
    invSave();
  }
});
el('add-line').addEventListener('click', addLine);
el('inv-save').addEventListener('click', invSave);
el('inv-delete').addEventListener('click', invDelete);
el('inv-clear').addEventListener('click', invClear);
document.querySelectorAll('.inv-nav [data-go]').forEach((b) => {
  b.addEventListener('click', () => invGo(Number(b.dataset.go)));
});

// ====================== الانتقال لفاتورة برقمها ======================
function openGotoDialog() {
  const { box, err, actions } = dialogShell('انتقال إلى فاتورة');
  const f = field('رقم الفاتورة', '');
  f.input.inputMode = 'numeric';
  // أرقام بس
  f.input.addEventListener('input', () => {
    const clean = f.input.value.replace(/[^0-9]/g, '');
    if (clean !== f.input.value) f.input.value = clean;
  });
  const row = document.createElement('div');
  row.className = 'dialog-row';
  row.append(f.wrap, actions);
  box.insertBefore(row, err.nextSibling);
  const go = async () => {
    const digits = f.input.value.trim();
    if (!digits) {
      err.textContent = 'اكتب رقم الفاتورة';
      f.input.focus();
      return;
    }
    try {
      const v = await invoke('inv_seek_no', { no: Number(digits) });
      closeDialog();
      invState.kind = v.kind;
      fillHeaderSelects();
      renderInvoice(v);
      const tabNo = v.kind === 1 ? 4 : 1;
      document.querySelectorAll('.tab').forEach((b) => {
        if (b.dataset.tab !== undefined) b.classList.toggle('active', b.dataset.tab === String(tabNo));
      });
      setStatus('تم فتح ' + (v.kind === 1 ? 'فاتورة بيع' : 'فاتورة شراء') + ' رقم ' + v.no);
    } catch (e) {
      err.textContent = typeof e === 'string' ? e : e.message;
      f.input.focus();
      f.input.select();
    }
  };
  f.input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      go();
    }
  });
  actions.append(button('إلغاء', '', closeDialog), button('انتقال', 'primary', go));
  f.input.focus();
}
el('inv-goto').addEventListener('click', openGotoDialog);

// ====================== شيبا الفاتورة في الشريط العلوي ======================
// بيظهروا بس وقت ما شاشة الفاتورة مفتوحة، وبيختفوا في باقي التبويبات
function syncTopChips() {
  const chips = el('topbar-chips');
  const inv = el('view-invoice');
  if (chips && inv) chips.hidden = inv.hidden;
}
new MutationObserver(syncTopChips).observe(el('view-invoice'), { attributes: true, attributeFilter: ['hidden'] });
syncTopChips();
