// سهل — الاستيراد من matching.
// نقرا ملف matching (hesabat_data.json)، نعرض السطور الجديدة من آخر استيراد بس،
// كل القيم قابلة للتعديل، وبعد التأكيد sahl_core بيكوّن الفواتير.
// القواعد: فاتورة لكل يوم على حدة (اليوم + الحساب = فاتورة)، وكل سطر بياخد الحساب
// اللي جنبه في الشاشة (الافتراضي الحساب الرئيسي)، والذبح بيتحوّل فواتير بيع بسعر زيرو.
// الحساب والحفظ في sahl_core عبر أوامر Tauri؛ الملف ده عرض وتعديل وتجميع للمعاينة.

const MATCH_KINDS = [
  { id: 'sheep', label: 'خراف', letter: 'خـ' },
  { id: 'goats', label: 'معز', letter: 'مـ' },
  { id: 'cows', label: 'أبقار', letter: 'بـ' },
  { id: 'service', label: 'خدمات', letter: '' },
];

// أرقام النافذة: نفس شكل باقي البرنامج (فواصل الآلاف، وكسور من غير أصفار زايدة)
function trimZeros(s) {
  return s.indexOf('.') >= 0 ? s.replace(/0+$/, '').replace(/\.$/, '') : s;
}
function mGroup(i) {
  return i.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
}
function mNum(x) {
  const n = Number(x || 0);
  return (n < 0 ? '-' : '') + trimZeros(Math.abs(n).toFixed(3));
}
function mMoney(x) {
  const n = Number(x || 0);
  const parts = Math.abs(n).toFixed(2).split('.');
  return (n < -0.005 ? '-' : '') + mGroup(parts[0]) + (parts[1] === '00' ? '' : '.' + parts[1]);
}
// السعر بالآلاف زي الملاحظات: 78,000 ← 78
function mThousands(x) {
  const v = Math.round((Number(x || 0) / 1000) * 100) / 100;
  const parts = v.toFixed(2).split('.');
  return mGroup(parts[0]) + (parts[1] === '00' ? '' : '.' + parts[1]);
}
// قراءة خانة كتبها المستخدم (بتقبل الأرقام العربية والفواصل)
function mParse(text) {
  const s = dateDigits(String(text == null ? '' : text))
    .replace(/[,٬،]/g, '')
    .replace(/٫/g, '.')
    .trim();
  const n = Number(s);
  return Number.isFinite(n) ? n : 0;
}

// ====================== الفتح ======================

async function matchingImport() {
  let prev = null;
  try {
    prev = await invoke('matching_open');
  } catch (e) {
    showError(e);
    return;
  }
  if (!prev) return; // المستخدم ألغى اختيار الملف
  // الحسابات والأصناف بتتقرا من قاعدة البيانات كل مرة النافذة تفتح،
  // مش من نسخة قديمة مخزنة في الذاكرة (حساب اتضاف بعد آخر فتح كان مش بيظهر)
  try {
    await freshLists();
  } catch (e) {
    showError(e);
    return;
  }
  openMatchingDialog(prev);
}

// ====================== الحسابات ======================

function accountLabel(account, sub) {
  const acc = ((invState.lists || {}).accounts || []).find((a) => a.id === account);
  if (!acc) return '—';
  if (!sub) return acc.name;
  const s = (acc.subs || []).find((x) => x.id === sub);
  return s ? acc.name + ' / ' + s.name : acc.name;
}

// قايمة الحسابات: الحساب الرئيسي، وتحته حساباته الفرعية
function impSection(title, hint) {
  const d = document.createElement('div');
  d.className = 'imp-sect';
  const t = document.createElement('span');
  t.className = 'imp-sect-title';
  t.textContent = title;
  d.appendChild(t);
  if (hint) {
    const h = document.createElement('span');
    h.className = 'imp-sect-hint';
    h.textContent = hint;
    d.appendChild(h);
  }
  return d;
}

function impTable(headers) {
  const scroll = document.createElement('div');
  scroll.className = 'imp-scroll';
  const table = document.createElement('table');
  table.className = 'imp-table';
  const thead = document.createElement('thead');
  const trh = document.createElement('tr');
  headers.forEach((t, i) => {
    const th = document.createElement('th');
    th.textContent = t.text;
    if (t.cls) th.className = t.cls;
    trh.appendChild(th);
  });
  thead.appendChild(trh);
  const tbody = document.createElement('tbody');
  table.append(thead, tbody);
  scroll.appendChild(table);
  return { scroll, tbody };
}

// ====================== أول استيراد: رصيد افتتاحي ======================

// أول استيراد والداتابيز فاضية: كل الموجود في الملف بيتحوّل رصيد افتتاحي كميات بس.
// مفيش فواتير، ولا أسعار، ولا حركة خزينة، والرصيد بيتسجل على الحساب الرئيسي.
function openOpeningDialog(prev) {
  const { box, err, actions } = dialogShell('الاستيراد الأول من ملف الحسابات الخارجي — رصيد افتتاحي');
  box.classList.add('wide');
  const content = document.createElement('div');
  content.className = 'imp-content';
  box.insertBefore(content, err.nextSibling);

  const rows = (prev.opening_balance || []).map((o) => ({
    kind: o.kind,
    label: o.label,
    // الرز والمصاحف مش في matching: بنسأل المستخدم عنهم، مش بنحط صفر
    manual: o.source === 'manual',
    qtyText: o.source === 'manual' ? '' : mNum(o.qty),
    existing: !!o.existing,
  }));
  const trRows = (prev.opening_treasury || []).map((t) => ({
    key: t.key,
    label: t.label,
    amountText: mMoney(t.amount),
    treasury: t.treasury || 0,
  }));
  const trOptions = prev.treasuries || [];

  const meta = document.createElement('div');
  meta.className = 'imp-meta';
  const addMeta = (text) => {
    const s = document.createElement('span');
    s.textContent = text;
    meta.appendChild(s);
  };
  addMeta('الملف: ' + (prev.file_name || 'hesabat_data.json'));
  addMeta('أيام الملف: ' + (prev.opening_days || 0) + ' يوم — ستُسجَّل مستوردة');
  addMeta('الحساب الرئيسي: ' + (prev.main_account || 'غير محدد — حدده من تبويب الحسابات'));
  addMeta('لن تُنشأ أي فواتير');
  content.appendChild(meta);

  const hint = document.createElement('div');
  hint.className = 'imp-hint';
  hint.textContent =
    'تُقرأ الحيوانات من الملف (المشتريات − الذبح). الرز والمصاحف غير موجودين في matching، فاكتب كميتها بنفسك. أرصدة الخزائن من صفحة الملخص، ولكل بند أن تغيّر الخزينة التي سيُسجَّل عليها.';
  content.appendChild(hint);

  const { tbody } = impTable([
    { text: 'النوع', cls: '' },
    { text: 'الكمية', cls: 'imp-num' },
    { text: 'المصدر / الصنف', cls: '' },
  ]);
  const inputs = [];
  rows.forEach((r) => {
    const tr = document.createElement('tr');
    const tdName = document.createElement('td');
    tdName.className = 'imp-note';
    tdName.textContent = r.label;
    const tdQty = document.createElement('td');
    const inp = document.createElement('input');
    inp.type = 'text';
    inp.className = 'imp-num';
    inp.inputMode = 'decimal';
    inp.value = r.qtyText;
    if (r.manual) inp.placeholder = 'اكتب الكمية';
    inp.addEventListener('input', () => {
      r.qtyText = inp.value;
      refresh();
    });
    tdQty.appendChild(inp);
    inputs.push({ r, inp });
    const tdFlag = document.createElement('td');
    tdFlag.className = r.manual ? 'imp-inv' : '';
    tdFlag.textContent = r.manual
      ? 'غير موجود في matching — اكتبها أنت'
      : (r.existing ? 'من الملف — موجود' : 'من الملف — سيُضاف');
    tr.append(tdName, tdQty, tdFlag);
    tbody.appendChild(tr);
  });
  content.appendChild(tbody.closest('.imp-scroll') || tbody);

  const sum = document.createElement('div');
  sum.className = 'imp-hint';
  content.appendChild(sum);

  // حساب الرصيد بالتفصيل — نفس سطور صفحة الملخص في matching للمراجعة
  const parts = prev.opening_parts || [];
  if (parts.length) {
    const sect = document.createElement('div');
    sect.className = 'imp-sect';
    const t = document.createElement('span');
    t.className = 'imp-sect-title';
    t.textContent = 'حساب الرصيد';
    const h = document.createElement('span');
    h.className = 'imp-sect-hint';
    h.textContent = 'نفس معادلة matching — قارنها بصفحة الملخص';
    sect.append(t, h);
    content.appendChild(sect);
    const { tbody: partsBody } = impTable([
      { text: 'البند', cls: '' },
      { text: 'خرفان', cls: 'imp-num' },
      { text: 'معاز', cls: 'imp-num' },
      { text: 'أبقار', cls: 'imp-num' },
    ]);
    parts.forEach((p) => {
      const tr = document.createElement('tr');
      if (p.strong) tr.className = 'carry';
      const c0 = document.createElement('td');
      c0.className = 'imp-note';
      c0.textContent = p.label;
      const cells = [p.sheep, p.goats, p.cows].map((v) => {
        const td = document.createElement('td');
        td.className = 'imp-num';
        td.textContent = v;
        return td;
      });
      tr.append(c0, ...cells);
      partsBody.appendChild(tr);
    });
    content.appendChild(partsBody.closest('.imp-scroll') || partsBody);
  }

  // أرصدة الخزائن: المبلغ + الخزينة اللي هيروح لها
  const trSect = document.createElement('div');
  trSect.className = 'imp-sect';
  const trTitle = document.createElement('span');
  trTitle.className = 'imp-sect-title';
  trTitle.textContent = 'أرصدة الخزائن الافتتاحية';
  const trHint = document.createElement('span');
  trHint.className = 'imp-sect-hint';
  trHint.textContent = 'من صفحة الملخص في matching — غيّر الخزينة إن أردت';
  trSect.append(trTitle, trHint);
  content.appendChild(trSect);

  const { tbody: trBody } = impTable([
    { text: 'البند', cls: '' },
    { text: 'المبلغ', cls: 'imp-num' },
    { text: 'الخزينة', cls: 'imp-acc' },
  ]);
  const trInputs = [];
  trRows.forEach((t) => {
    const tr = document.createElement('tr');
    const tdName = document.createElement('td');
    tdName.className = 'imp-note';
    tdName.textContent = t.label;
    const tdAmt = document.createElement('td');
    const inp = document.createElement('input');
    inp.type = 'text';
    inp.className = 'imp-num';
    inp.inputMode = 'decimal';
    inp.value = t.amountText;
    inp.addEventListener('input', () => {
      t.amountText = inp.value;
    });
    tdAmt.appendChild(inp);
    const tdTr = document.createElement('td');
    tdTr.className = 'imp-acc';
    const sel = document.createElement('select');
    const none = document.createElement('option');
    none.value = '0';
    none.textContent = '— اختر خزينة —';
    sel.appendChild(none);
    trOptions.forEach((o) => {
      const op = document.createElement('option');
      op.value = String(o.id);
      op.textContent = o.name;
      sel.appendChild(op);
    });
    sel.value = String(t.treasury || 0);
    sel.addEventListener('change', () => {
      t.treasury = Number(sel.value) || 0;
    });
    tdTr.appendChild(sel);
    tr.append(tdName, tdAmt, tdTr);
    trBody.appendChild(tr);
    trInputs.push({ t, inp, sel });
  });
  content.appendChild(trBody.closest('.imp-scroll') || trBody);

  const animalKinds = ['sheep', 'goats', 'cows'];
  function refresh() {
    let animals = 0;
    let parts = [];
    inputs.forEach(({ r, inp }) => {
      const q = mParse(inp.value);
      if (q > 0) parts.push(mNum(q) + ' ' + r.label);
      if (animalKinds.indexOf(r.kind) >= 0) animals += q;
    });
    sum.textContent = (parts.length ? 'الرصيد: ' + parts.join(' + ') + ' | ' : '') + 'مجموع الحيوانات: ' + mNum(animals);
  }
  refresh();

  const confirmBtn = button('تأكيد الرصيد الافتتاحي', 'primary', async () => {
    // الرز والمصاحف لازم يكتبهم بنفسه (حتى لو صفر) — مش بنفترض عنهم
    const missing = inputs.filter(({ r, inp }) => r.manual && String(inp.value).trim() === '');
    if (missing.length) {
      err.textContent = 'اكتب كمية ' + missing.map(({ r }) => r.label).join(' و') + ' (اكتب 0 إن لم يوجد)';
      return;
    }
    const noTr = trInputs.filter(({ t, inp }) => mParse(inp.value) !== 0 && !t.treasury);
    if (noTr.length) {
      err.textContent = 'اختر الخزينة التي سيُسجَّل عليها مبلغ «' + noTr.map(({ t }) => t.label).join('» و«') + '»';
      return;
    }
    confirmBtn.disabled = true;
    try {
      const out = await invoke('matching_commit_opening', {
        path: prev.path || '',
        opening: inputs.map(({ r, inp }) => ({ kind: r.kind, qty: String(inp.value) })),
        treasury: trInputs.map(({ t, inp }) => ({ key: t.key, amount: String(inp.value), treasury: t.treasury || 0 })),
      });
      closeDialog();
      // نوديه على تبويب حركة المخزن عشان يشوف الرصيد، وبعدها نعرض رسالة التأكيد
      await showTab(3);
      setStatus(out.message || 'تم تسجيل الرصيد الافتتاحي');
    } catch (e) {
      confirmBtn.disabled = false;
      err.textContent = typeof e === 'string' ? e : (e && e.message) || String(e);
    }
  });
  actions.append(button('إلغاء', 'ghost', closeDialog), confirmBtn);
}

// ====================== حساب بند الخدمة ======================
// كل بند خدمة بيتسأل على أنهي حساب يتحط — وفيه زرار «حساب جديد» جوه نفس النافذة.
// الاختيار للاستيراد الحالي بس، ومش بيتخزن كإعداد دائم.
// ====================== نافذة المراجعة ======================

function openMatchingDialog(prev) {
  if (prev && prev.first_import) {
    openOpeningDialog(prev);
    return;
  }
  const { box, err, actions } = dialogShell('استيراد ملف حسابات خارجي');
  box.classList.add('wide');
  // كل حاجة بتتحط في حاوية واحدة بالترتيب (الـ dialog فيه العنوان والخطأ والأزرار)
  const content = document.createElement('div');
  content.className = 'imp-content';
  box.insertBefore(content, err.nextSibling);

  const mainAccount = prev.main_account_id || 0;
  const rows = (prev.rows || []).map((r) => ({
    key: r.key,
    customer: r.customer,
    date: r.date,
    origDate: r.date,
    kind: r.kind,
    qtyText: mNum(r.qty),
    priceText: r.kind === 'carry' ? '' : mMoney(r.price),
    totalText: mMoney(r.total),
    note: r.note || '',
    account: mainAccount,
    sub: 0,
    carry: !!r.carry,
    on: !r.carry,
    totalManual: false,
  }));
  const opening = (prev.opening || []).map((o) => ({ kind: o.kind, label: o.label, date: o.date || '', qtyText: mNum(o.qty) }));
  const days = (prev.slaughter || []).map((d) => ({
    key: d.key,
    date: d.date,
    origDate: d.date,
    sheepText: mNum(d.sheep),
    goatsText: mNum(d.goats),
    cowsText: mNum(d.cows),
    riceText: '',
    on: true,
  }));

  // ---------- سطر المعلومات ----------
  const meta = document.createElement('div');
  meta.className = 'imp-meta';
  const addMeta = (text) => {
    const s = document.createElement('span');
    s.textContent = text;
    meta.appendChild(s);
  };
  addMeta('الملف: ' + (prev.file_name || 'hesabat_data.json'));
  addMeta(prev.last_import ? 'آخر استيراد: ' + prev.last_import : 'أول استيراد — لا توجد أيام محفوظة سابقًا');
  addMeta('أيام شراء جديدة: ' + (prev.new_days || 0) + ' يوم — ' + rows.length + ' سطر');
  if (days.length) addMeta('أيام ذبح جديدة: ' + days.length);
  if (prev.ignored_days) addMeta('أيام شراء قديمة تم تجاهلها: ' + prev.ignored_days);
  if (prev.ignored_slaughter) addMeta('أيام ذبح قديمة تم تجاهلها: ' + prev.ignored_slaughter);
  if (prev.skipped_rows) addMeta('سطور فارغة تم تخطيها: ' + prev.skipped_rows);
  content.appendChild(meta);

  if (!rows.length && !days.length && !opening.length) {
    const none = document.createElement('div');
    none.className = 'imp-none';
    none.textContent = prev.last_import
      ? 'لا توجد أيام جديدة من آخر استيراد (' + prev.last_import + '). أي يوم سبق استيراده يُتجاهل بالكامل.'
      : 'لا يحتوي الملف على سطور للاستيراد.';
    content.appendChild(none);
    actions.append(button('حسنًا', 'primary', closeDialog));
    return;
  }

  if ((prev.new_items || []).length) {
    const ni = document.createElement('div');
    ni.className = 'imp-warn';
    ni.textContent =
      'أصناف غير موجودة في البرنامج: ' +
      prev.new_items.join('، ') +
      ' — الاستيراد لا ينشئ أصنافًا جديدة. تُسجَّل سطور الخدمة على صنف الخدمات الذي تختاره، ويجب أن تكون أصناف الماشية موجودة من تبويب البيانات الأساسية.';
    content.appendChild(ni);
  }

  // ---------- ترويسة: الحساب والدفع ----------
  const head = document.createElement('div');
  head.className = 'imp-head';
  const who = document.createElement('div');
  who.className = 'imp-fixed';
  const mk = (label, value) => {
    const d = document.createElement('div');
    const l = document.createElement('span');
    l.textContent = label;
    const v = document.createElement('b');
    v.textContent = value;
    d.append(l, v);
    return d;
  };
  who.append(
    mk('الحساب', prev.main_account || 'لا يوجد حساب رئيسي'),
    mk('الدفع', 'نقدي'),
    mk('التقسيم', 'فاتورة لكل يوم')
  );
  // الخزينة بتتختار هنا: مفيش استيراد من غير خزينة (يعني مفيش فواتير مسودة ولا تكرار بعد كده)
  const treasuryList = prev.treasury_list || [];
  const treasuryWrap = document.createElement('div');
  treasuryWrap.className = 'imp-fixed imp-treasury';
  const treasuryLabel = document.createElement('span');
  treasuryLabel.textContent = 'الخزينة';
  const treasurySel = document.createElement('select');
  treasuryList.forEach((t) => {
    const o = document.createElement('option');
    o.value = String(t.id);
    o.textContent = t.name;
    treasurySel.appendChild(o);
  });
  if (prev.treasury_id) treasurySel.value = String(prev.treasury_id);
  treasuryWrap.append(treasuryLabel, treasurySel);
  who.appendChild(treasuryWrap);
  head.appendChild(who);
  content.appendChild(head);
  if (!treasuryList.length) {
    err.textContent =
      'لا توجد خزينة في البرنامج — أنشئ خزينة من تبويب البيانات الأساسية أولًا، فالاستيراد لا ينشئ فواتير مسودة.';
  }

  // ---------- الحسابات: قوايم بتتحدث كلها لما يتعمل حساب جديد ----------
  // كل سطر (وكل بند خدمة) ليه قايمة حساب جنبه جوه نفس الشاشة — مفيش نافذة تانية.
  const accSelects = [];
  function fillAccSelect(sel, account, sub) {
    const accounts = (invState.lists && invState.lists.accounts) || [];
    sel.textContent = '';
    accounts.forEach((a) => {
      const o = document.createElement('option');
      o.value = a.id + ':0';
      o.textContent = a.name;
      sel.appendChild(o);
      (a.subs || []).forEach((s) => {
        const os = document.createElement('option');
        os.value = a.id + ':' + s.id;
        os.textContent = a.name + ' / ' + s.name;
        sel.appendChild(os);
      });
    });
    const want = account + ':' + (sub || 0);
    const has = Array.prototype.some.call(sel.options, (o) => o.value === want);
    sel.value = has ? want : sel.options.length ? sel.options[0].value : '';
  }
  function accPicker(state, onChange) {
    const sel = document.createElement('select');
    sel.className = 'imp-acc-sel';
    fillAccSelect(sel, state.account, state.sub);
    sel.addEventListener('change', () => {
      const p = sel.value.split(':');
      state.account = Number(p[0]) || 0;
      state.sub = Number(p[1]) || 0;
      if (onChange) onChange();
    });
    accSelects.push({ sel, state });
    return sel;
  }
  function refreshAccSelects() {
    accSelects.forEach(({ sel, state }) => fillAccSelect(sel, state.account, state.sub));
  }

  // ---------- جدول سطور الشراء (الماشية والترحيل) ----------
  const buyRows = rows.filter((r) => r.kind !== 'service');
  if (buyRows.length) {
    content.appendChild(
      impSection('سطور الشراء الجديدة', 'حدد السطور التي تدخل، وكل قيمة قابلة للتعديل — والحساب بجانب كل سطر')
    );
  }
  const buy = impTable([
    { text: 'استيراد', cls: 'c-on' },
    { text: 'التاريخ' },
    { text: 'التاجر' },
    { text: 'النوع' },
    { text: 'الكمية', cls: 'c-num' },
    { text: 'السعر', cls: 'c-num' },
    { text: 'الإجمالي', cls: 'c-num' },
    { text: 'الحساب' },
    { text: 'الفاتورة' },
    { text: 'الملاحظات' },
  ]);
  const invCells = [];
  if (buyRows.length) content.appendChild(buy.scroll);

  buyRows.forEach((r) => {
    const tr = document.createElement('tr');
    if (r.carry) tr.className = 'carry';

    const tdOn = document.createElement('td');
    tdOn.className = 'c-on';
    const cb = document.createElement('input');
    cb.type = 'checkbox';
    cb.checked = r.on;
    cb.disabled = r.carry;
    cb.title = r.carry ? 'رصيد افتتاحي: يُسجَّل في الحساب لا في فاتورة شراء' : 'حدد ما إذا كان السطر يدخل الفاتورة';
    cb.addEventListener('change', () => {
      r.on = cb.checked;
      tr.classList.toggle('off', !r.on);
      refresh();
    });
    tdOn.appendChild(cb);

    const tdDate = document.createElement('td');
    const dateInput = document.createElement('input');
    dateInput.type = 'text';
    dateInput.className = 'imp-date';
    dateInput.inputMode = 'numeric';
    dateInput.maxLength = 10;
    dateInput.value = isoToDmy(r.date);
    dateInput.dataset.iso = r.date;
    dateInput.addEventListener('blur', () => {
      tidyInput(dateInput);
      r.date = isoOf(dateInput);
      refresh();
    });
    dateInput.addEventListener('change', () => {
      tidyInput(dateInput);
      r.date = isoOf(dateInput);
      refresh();
    });
    tdDate.appendChild(dateInput);
    attachDatePicker(dateInput);

    const tdWho = document.createElement('td');
    tdWho.className = 'imp-who';
    tdWho.textContent = r.customer;

    const tdKind = document.createElement('td');
    const kindSel = document.createElement('select');
    MATCH_KINDS.forEach((k) => {
      const o = document.createElement('option');
      o.value = k.id;
      o.textContent = k.label;
      kindSel.appendChild(o);
    });
    if (r.carry) {
      const o = document.createElement('option');
      o.value = 'carry';
      o.textContent = 'رصيد افتتاحي';
      kindSel.appendChild(o);
      kindSel.value = 'carry';
      kindSel.disabled = true;
    } else {
      kindSel.value = r.kind;
      kindSel.addEventListener('change', () => {
        r.kind = kindSel.value;
        refresh();
      });
    }
    tdKind.appendChild(kindSel);

    const numCell = (value, cls, onChange) => {
      const td = document.createElement('td');
      const inp = document.createElement('input');
      inp.type = 'text';
      inp.className = 'imp-num ' + (cls || '');
      inp.inputMode = 'decimal';
      inp.value = value;
      inp.addEventListener('input', () => onChange(inp));
      inp.addEventListener('blur', () => {
        inp.value = cls === 'qty' ? mNum(mParse(inp.value)) : mMoney(mParse(inp.value));
      });
      td.appendChild(inp);
      return { td, inp };
    };

    const qty = numCell(r.qtyText, 'qty', (inp) => {
      r.qtyText = inp.value;
      const q = mParse(inp.value);
      if (r.totalManual) {
        if (q > 0) r.priceText = mMoney(mParse(r.totalText) / q);
      } else {
        r.totalText = mMoney(q * mParse(r.priceText));
      }
      price.inp.value = r.priceText;
      total.inp.value = r.totalText;
      refresh();
    });

    const price = numCell(r.priceText, 'price', (inp) => {
      r.priceText = inp.value;
      const q = mParse(r.qtyText);
      r.totalManual = false;
      r.totalText = mMoney(q * mParse(inp.value));
      total.inp.value = r.totalText;
      refresh();
    });

    const total = numCell(r.totalText, 'total', (inp) => {
      r.totalText = inp.value;
      const q = mParse(r.qtyText);
      r.totalManual = true;
      if (q > 0) r.priceText = mMoney(mParse(inp.value) / q);
      price.inp.value = r.priceText;
      refresh();
    });

    // الحساب جنب كل سطر جوه الجدول نفسه (الافتراضي الحساب الرئيسي)
    const tdAcc = document.createElement('td');
    tdAcc.className = 'imp-acc';
    if (r.carry) {
      const s = document.createElement('span');
      s.className = 'imp-acc-fixed';
      s.textContent = '—';
      tdAcc.appendChild(s);
    } else {
      tdAcc.appendChild(accPicker(r, refresh));
    }

    // الفاتورة اللي السطر بيروح لها: (اليوم + الحساب)
    const tdInv = document.createElement('td');
    const invSpan = document.createElement('span');
    invSpan.className = 'imp-inv';
    tdInv.appendChild(invSpan);
    invCells.push({ r, span: invSpan });

    const tdNote = document.createElement('td');
    const noteInput = document.createElement('input');
    noteInput.type = 'text';
    noteInput.className = 'imp-note';
    noteInput.value = r.note;
    noteInput.title = 'ملاحظات السطر القادمة من matching';
    noteInput.addEventListener('input', () => {
      r.note = noteInput.value;
      refresh();
    });
    tdNote.appendChild(noteInput);

    tr.append(tdOn, tdDate, tdWho, tdKind, qty.td, price.td, total.td, tdAcc, tdInv, tdNote);
    buy.tbody.appendChild(tr);
  });

  // ---------- بنود الخدمات: سطر لكل (اسم + يوم)، والحساب جنبه ----------
  // البند اللي بيتكرر في أكتر من يوم بيتقسم لسطر لكل يوم، وكل سطر بتاريخه المستقل.
  // الحساب اللي يتختار بيتطبق على سطور اليوم الواحد بس.
  let svcGroups = [];

  function buildSvcGroups() {
    const list = [];
    const map = new Map();
    const nameOrder = [];
    rows.forEach((r) => {
      if (r.kind !== 'service' || r.carry) return;
      const name = String(r.note || '').trim().replace(/\s+/g, ' ') || 'خدمات';
      const key = name + '|' + r.date;
      let g = map.get(key);
      if (!g) {
        g = {
          name,
          date: r.date,
          lines: [],
          account: r.account || mainAccount,
          sub: r.sub || 0,
          on: !!r.on,
          qtyText: '',
          priceText: '',
          totalText: '',
          sel: null,
        };
        map.set(key, g);
        list.push(g);
        if (nameOrder.indexOf(name) < 0) nameOrder.push(name);
      }
      g.lines.push(r);
    });
    // أيام نفس البند تتجاور، والأسماء بترتيب ظهورها في الملف
    list.sort((a, b) => {
      const d = nameOrder.indexOf(a.name) - nameOrder.indexOf(b.name);
      if (d) return d;
      return a.date < b.date ? -1 : a.date > b.date ? 1 : 0;
    });
    list.forEach(syncGroup);
    svcGroups = list;
  }

  function svcLineTotal(r) {
    const t = String(r.totalText).trim();
    return t === '' ? mParse(r.qtyText) * mParse(r.priceText) : mParse(r.totalText);
  }
  function syncGroup(g) {
    const q = g.lines.reduce((s, r) => s + mParse(r.qtyText), 0);
    const t = g.lines.reduce((s, r) => s + svcLineTotal(r), 0);
    g.qtyText = mNum(q);
    g.totalText = mMoney(t);
    g.priceText = mMoney(q > 0 ? t / q : 0);
  }
  // تعديل الكمية أو الإجمالي على بند متكرر بيتوزّع على سطوره بنفس النسبة
  function scaleGroup(g, qty, total) {
    const oldQty = g.lines.reduce((s, r) => s + mParse(r.qtyText), 0);
    const oldTotal = g.lines.reduce((s, r) => s + svcLineTotal(r), 0);
    if (qty > 0 && oldQty > 0 && Math.abs(qty - oldQty) > 0.0005) {
      const k = qty / oldQty;
      g.lines.forEach((r) => {
        r.qtyText = mNum(mParse(r.qtyText) * k);
        r.totalText = mMoney(svcLineTotal(r) * k);
        r.totalManual = true;
      });
    }
    if (total >= 0 && oldTotal > 0 && Math.abs(total - oldTotal) > 0.005) {
      const k = total / oldTotal;
      g.lines.forEach((r) => {
        r.totalText = mMoney(svcLineTotal(r) * k);
        r.totalManual = true;
      });
    }
    g.lines.forEach((r) => {
      const q = mParse(r.qtyText);
      r.priceText = mMoney(q > 0 ? svcLineTotal(r) / q : 0);
    });
    syncGroup(g);
  }

  // الحساب اللي يتختار لسطر خدمة بيتكتب على سطور اليوم الواحد
  function setGroupAccount(g, account, sub) {
    g.account = account;
    g.sub = sub || 0;
    g.lines.forEach((r) => {
      r.account = g.account;
      r.sub = g.sub;
    });
    if (g.sel) g.sel.value = g.account + ':' + g.sub;
  }

  let svcItemSel = null;
  const svcCells = [];
  let svcFocus = null; // آخر بند خدمة اتلمس حسابه — الحساب الجديد بيتحط عليه

  if (rows.some((r) => r.kind === 'service' && !r.carry)) {
    buildSvcGroups();
    content.appendChild(
      impSection('بنود الخدمات', 'سطر لكل يوم — كل بند خدمة في فاتورة منفصلة، وكل سطر بتاريخه وحسابه')
    );
    const svc = impTable([
      { text: 'استيراد', cls: 'c-on' },
      { text: 'بند الخدمة' },
      { text: 'التاريخ' },
      { text: 'الكمية', cls: 'c-num' },
      { text: 'السعر', cls: 'c-num' },
      { text: 'الإجمالي', cls: 'c-num' },
      { text: 'الحساب' },
      { text: 'الفواتير' },
    ]);
    svc.scroll.classList.add('short');
    content.appendChild(svc.scroll);

    // الجدول بيتبني من جديد بعد تغيير تاريخ سطر، عشان السطور تترتب على أيامها
    function paintSvcRows() {
      svc.tbody.textContent = '';
      svcCells.length = 0;
      svcFocus = null;

      svcGroups.forEach((g) => {
        const tr = document.createElement('tr');

        const tdOn = document.createElement('td');
        tdOn.className = 'c-on';
        const cb = document.createElement('input');
        cb.type = 'checkbox';
        cb.checked = g.on;
        cb.addEventListener('change', () => {
          g.on = cb.checked;
          g.lines.forEach((r) => (r.on = g.on));
          tr.classList.toggle('off', !g.on);
          refresh();
        });
        tdOn.appendChild(cb);

        const tdName = document.createElement('td');
        tdName.className = 'imp-note';
        const nm = document.createElement('b');
        nm.textContent = g.name;
        tdName.appendChild(nm);

        // تاريخ السطر — نفس خانة تاريخ سطور الشراء
        const tdDate = document.createElement('td');
        const dateInput = document.createElement('input');
        dateInput.type = 'text';
        dateInput.className = 'imp-date';
        dateInput.inputMode = 'numeric';
        dateInput.maxLength = 10;
        dateInput.value = isoToDmy(g.date);
        dateInput.dataset.iso = g.date;
        const applyDate = () => {
          tidyInput(dateInput);
          const iso = isoOf(dateInput);
          if (!iso || iso === g.date) {
            dateInput.value = isoToDmy(g.date);
            return;
          }
          g.lines.forEach((r) => (r.date = iso));
          g.date = iso;
          // ممكن ينضم لبند تاني في نفس اليوم، أو يتقسم
          buildSvcGroups();
          paintSvcRows();
          paintSvcTarget();
          refresh();
        };
        dateInput.addEventListener('blur', applyDate);
        dateInput.addEventListener('change', applyDate);
        tdDate.appendChild(dateInput);
        attachDatePicker(dateInput);

        const svcNum = (key, cls) => {
          const td = document.createElement('td');
          const inp = document.createElement('input');
          inp.type = 'text';
          inp.className = 'imp-num ' + cls;
          inp.inputMode = 'decimal';
          inp.value = g[key];
          inp.addEventListener('change', () => {
            if (key === 'qtyText') scaleGroup(g, mParse(inp.value), -1);
            else scaleGroup(g, -1, mParse(inp.value));
            inp.value = g[key];
            total.inp.value = g.totalText;
            price.inp.value = g.priceText;
            refresh();
          });
          inp.addEventListener('blur', () => {
            inp.value = g[key];
          });
          td.appendChild(inp);
          return { td, inp };
        };
        const qty = svcNum('qtyText', 'qty');
        const price = svcNum('priceText', 'price');
        price.inp.readOnly = true;
        price.inp.classList.add('imp-ro');
        const total = svcNum('totalText', 'total');

        const tdAcc = document.createElement('td');
        tdAcc.className = 'imp-acc';
        // الحساب اللي يتختار للسطر بيتكتب على سطور اليوم الواحد
        g.sel = accPicker(g, () => {
          setGroupAccount(g, g.account, g.sub);
          refresh();
        });
        g.sel.addEventListener('focus', () => {
          svcFocus = g;
          paintSvcTarget();
        });
        tdAcc.appendChild(g.sel);

        const tdInv = document.createElement('td');
        const invSpan = document.createElement('span');
        invSpan.className = 'imp-inv';
        tdInv.appendChild(invSpan);
        svcCells.push({ g, span: invSpan });

        tr.append(tdOn, tdName, tdDate, qty.td, price.td, total.td, tdAcc, tdInv);
        svc.tbody.appendChild(tr);
      });
    }

    paintSvcRows();

    // ---------- شريط تحت جدول الخدمات: الصنف + حساب جديد ----------
    const foot = document.createElement('div');
    foot.className = 'imp-svc-foot';

    const itemWrap = document.createElement('div');
    itemWrap.className = 'imp-svc-item';
    const itemLabel = document.createElement('span');
    itemLabel.textContent = 'تُسجَّل سطور الخدمة على صنف:';
    svcItemSel = document.createElement('select');
    const items = ((invState.lists && invState.lists.items) || []).slice();
    items.sort((a, b) => (a.service === b.service ? 0 : a.service ? -1 : 1));
    items.forEach((it) => {
      const o = document.createElement('option');
      o.value = String(it.id);
      o.textContent = it.service ? it.name + ' — خدمة' : it.name;
      svcItemSel.appendChild(o);
    });
    const svcNamed = items.find((it) => String(it.name || '').trim() === 'خدمات');
    if (svcNamed) svcItemSel.value = String(svcNamed.id);
    itemWrap.append(itemLabel, svcItemSel);
    foot.appendChild(itemWrap);

    const addWrap = document.createElement('div');
    addWrap.className = 'imp-svc-add';
    const addLabel = document.createElement('span');
    addLabel.textContent = 'حساب جديد:';
    const addInput = document.createElement('input');
    addInput.type = 'text';
    addInput.placeholder = 'اسم الحساب';
    const addBtn = button('إضافة الحساب', '', async () => {
      const name = addInput.value.trim();
      if (!name) {
        err.textContent = 'اكتب اسم الحساب الجديد';
        addInput.focus();
        return;
      }
      addBtn.disabled = true;
      try {
        setLists(await invoke('add_entry', { kind: 'accounts', name }));
        const added = ((invState.lists && invState.lists.accounts) || []).find(
          (a) => String(a.name || '').trim() === name
        );
        const target = svcFocus || svcGroups[0];
        if (added && target) setGroupAccount(target, added.id, 0);
        refreshAccSelects();
        if (added && target && target.sel) target.sel.value = added.id + ':0';
        addInput.value = '';
        err.textContent = '';
        setStatus(target ? 'تمت إضافة الحساب «' + name + '» وتم اختياره لبند «' + target.name + '»' : 'تمت إضافة الحساب «' + name + '»');
        refresh();
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : (e && e.message) || String(e);
      } finally {
        addBtn.disabled = false;
      }
    });
    addWrap.append(addLabel, addInput, addBtn);
    foot.appendChild(addWrap);

    const targetNote = document.createElement('div');
    targetNote.className = 'imp-svc-target';
    foot.appendChild(targetNote);
    content.appendChild(foot);

    function paintSvcTarget() {
      targetNote.textContent = svcFocus
        ? 'سيُختار الحساب الجديد لبند «' + svcFocus.name + '»'
        : 'سيُختار الحساب الجديد لبند «' + (svcGroups[0] ? svcGroups[0].name : '') + '»';
    }
    paintSvcTarget();
  }
  // ---------- الرصيد الافتتاحي للمخزون ----------
  if (opening.length) {
    content.appendChild(
      impSection('الرصيد الافتتاحي للمخزون', 'من سطور الترحيل — يُسجَّل على الصنف لا كفاتورة شراء')
    );
    const box = document.createElement('div');
    box.className = 'imp-opening';
    opening.forEach((o) => {
      const f = document.createElement('label');
      f.className = 'imp-open-fld';
      const l = document.createElement('span');
      l.textContent = o.label;
      const inp = document.createElement('input');
      inp.type = 'text';
      inp.className = 'imp-num';
      inp.inputMode = 'decimal';
      inp.value = o.qtyText;
      inp.addEventListener('input', () => {
        o.qtyText = inp.value;
      });
      inp.addEventListener('blur', () => {
        inp.value = mNum(mParse(inp.value));
      });
      f.append(l, inp);
      box.appendChild(f);
    });
    content.appendChild(box);
  }

  // ---------- جدول الذبح اليومي ----------
  if (days.length) {
    content.appendChild(
      impSection('الذبح اليومي — كم بلغ الرز في كل يوم؟', 'فاتورة بيع لكل يوم: الحيوانات + الرز، جميعها بسعر صفر')
    );
    const sale = impTable([
      { text: 'استيراد', cls: 'c-on' },
      { text: 'التاريخ' },
      { text: 'خراف', cls: 'c-num' },
      { text: 'معز', cls: 'c-num' },
      { text: 'أبقار', cls: 'c-num' },
      { text: 'الرز', cls: 'c-num' },
    ]);
    sale.scroll.classList.add('short');
    content.appendChild(sale.scroll);

    days.forEach((d) => {
      const tr = document.createElement('tr');
      const tdOn = document.createElement('td');
      tdOn.className = 'c-on';
      const cb = document.createElement('input');
      cb.type = 'checkbox';
      cb.checked = d.on;
      cb.addEventListener('change', () => {
        d.on = cb.checked;
        tr.classList.toggle('off', !d.on);
        refresh();
      });
      tdOn.appendChild(cb);

      const tdDate = document.createElement('td');
      const dateInput = document.createElement('input');
      dateInput.type = 'text';
      dateInput.className = 'imp-date';
      dateInput.inputMode = 'numeric';
      dateInput.maxLength = 10;
      dateInput.value = isoToDmy(d.date);
      dateInput.dataset.iso = d.date;
      dateInput.addEventListener('blur', () => {
        tidyInput(dateInput);
        d.date = isoOf(dateInput);
        refresh();
      });
      dateInput.addEventListener('change', () => {
        tidyInput(dateInput);
        d.date = isoOf(dateInput);
        refresh();
      });
      tdDate.appendChild(dateInput);
      attachDatePicker(dateInput);

      const cell = (key, value, placeholder) => {
        const td = document.createElement('td');
        const inp = document.createElement('input');
        inp.type = 'text';
        inp.className = 'imp-num';
        inp.inputMode = 'decimal';
        inp.value = value;
        if (placeholder) inp.placeholder = placeholder;
        inp.addEventListener('input', () => {
          d[key] = inp.value;
          refresh();
        });
        inp.addEventListener('blur', () => {
          inp.value = mNum(mParse(inp.value));
        });
        td.appendChild(inp);
        return td;
      };

      tr.append(
        tdOn,
        tdDate,
        cell('sheepText', d.sheepText),
        cell('goatsText', d.goatsText),
        cell('cowsText', d.cowsText),
        cell('riceText', d.riceText, 'كم الرز؟')
      );
      sale.tbody.appendChild(tr);
    });
  }

  // ---------- أيام قديمة تغيّرت في matching ----------
  // اليوم المستورد سابقًا قبل كده وأرقامه بقت مختلفة: بنعرض الفرق بس، ولو المستخدم علّم
  // عليه بيتضاف الفرق كفاتورة تعديل — اليوم كله مش بيتكرر.
  const changedDays = (prev.changed || []).map((c) => ({
    key: c.key,
    date: c.date,
    sale: !!c.sale,
    kindLabel: c.kind_label || (c.sale ? 'ذبح' : 'شراء'),
    oldText: c.old_text || '',
    newText: c.new_text || '',
    diffText: c.diff_text || '',
    lessText: c.less_text || '',
    note: c.note || '',
    diffTotalText: c.diff_total_text || '',
    hasLines: (c.lines || []).length > 0,
    on: false,
  }));
  if (changedDays.length) {
    content.appendChild(
      impSection(
        'أيام قديمة تغيّرت',
        'سُبق استيرادها وتغيّرت أرقامها في matching — حدد إن أردت إضافة الفرق فقط كفاتورة تعديل'
      )
    );
    const ch = impTable([
      { text: 'تعديل', cls: 'c-on' },
      { text: 'اليوم' },
      { text: 'النوع' },
      { text: 'المستورد سابقًا' },
      { text: 'الموجود في الملف' },
      { text: 'الفرق' },
      { text: 'الإجمالي', cls: 'c-num' },
      { text: 'ملاحظة' },
    ]);
    ch.scroll.classList.add('short');
    content.appendChild(ch.scroll);
    changedDays.forEach((c) => {
      const tr = document.createElement('tr');
      const tdOn = document.createElement('td');
      tdOn.className = 'c-on';
      const cb = document.createElement('input');
      cb.type = 'checkbox';
      cb.checked = false;
      cb.disabled = !c.hasLines;
      cb.title = c.hasLines
        ? 'حدد لإضافة الفرق فقط كفاتورة تعديل'
        : 'لا توجد كميات تُضاف كفرق — هذا تغيير في السعر أو في سطور الخدمة';
      cb.addEventListener('change', () => {
        c.on = cb.checked;
        tr.classList.toggle('off', !c.on);
        refresh();
      });
      tdOn.appendChild(cb);

      const tdDate = document.createElement('td');
      tdDate.textContent = isoToDmy(c.date);
      const tdKind = document.createElement('td');
      tdKind.textContent = c.kindLabel;
      const tdOld = document.createElement('td');
      tdOld.className = 'imp-old';
      tdOld.textContent = c.oldText;
      const tdNew = document.createElement('td');
      tdNew.className = 'imp-old';
      tdNew.textContent = c.newText;
      const tdDiff = document.createElement('td');
      tdDiff.className = 'imp-diff';
      const plus = document.createElement('b');
      plus.textContent = c.diffText || '—';
      tdDiff.appendChild(plus);
      if (c.lessText) {
        const less = document.createElement('span');
        less.className = 'imp-less';
        less.textContent = ' (ناقص في الملف: ' + c.lessText + ' — لا يُحذف)';
        tdDiff.appendChild(less);
      }
      const tdTotal = document.createElement('td');
      tdTotal.className = 'c-num';
      tdTotal.textContent = c.diffTotalText || '—';
      const tdNote = document.createElement('td');
      tdNote.className = 'imp-old';
      tdNote.textContent = c.note || '';
      tr.append(tdOn, tdDate, tdKind, tdOld, tdNew, tdDiff, tdTotal, tdNote);
      if (!c.hasLines) tr.classList.add('off');
      ch.tbody.appendChild(tr);
    });
  }

  // ---------- ملخص الفواتير ----------
  const plan = document.createElement('div');
  plan.className = 'imp-plan';
  const planLines = document.createElement('div');
  planLines.className = 'imp-plan-lines';
  const planHead = document.createElement('div');
  planHead.className = 'imp-plan-head';
  planHead.textContent = 'الفواتير التي ستُنشأ';
  const planBody = document.createElement('div');
  planBody.className = 'imp-plan-body';
  planLines.append(planHead, planBody);

  const side = document.createElement('div');
  side.className = 'imp-plan-side';
  const lineTotal = document.createElement('div');
  lineTotal.className = 'imp-total-line';
  const lineCount = document.createElement('div');
  lineCount.className = 'imp-small';
  const check = document.createElement('div');
  check.className = 'imp-check';
  const notesBox = document.createElement('div');
  notesBox.className = 'imp-notes-box';
  const notesLabel = document.createElement('span');
  notesLabel.textContent = 'ملاحظات أول فاتورة شراء';
  const notesValue = document.createElement('b');
  notesValue.className = 'imp-notes';
  notesBox.append(notesLabel, notesValue);
  side.append(lineTotal, lineCount, check, notesBox);
  plan.append(planLines, side);
  content.appendChild(plan);

  // ---------- تجميع زي sahl_core: (اليوم + الحساب) = فاتورة ----------
  function buildGroups() {
    const map = new Map();
    rows.forEach((r) => {
      if (!r.on || r.carry) return;
      const q = mParse(r.qtyText);
      if (!(q > 0)) return;
      const t = String(r.totalText).trim() === '' ? q * mParse(r.priceText) : mParse(r.totalText);
      const isService = r.kind === 'service';
      const acc = isService ? r.account || mainAccount : mainAccount;
      const sub = isService ? r.sub || 0 : 0;
      // كل بند خدمة فاتورته لوحده: (اليوم + الحساب + اسم الخدمة)، والحيوانات فاتورة اليوم
      const name = isService ? String(r.note || '').trim() || 'خدمات' : '';
      const key = r.date + '|' + acc + ':' + sub + (isService ? '|svc:' + name : '');
      if (!map.has(key)) map.set(key, { date: r.date, account: acc, sub, animals: {}, services: new Map() });
      const g = map.get(key);
      if (isService) {
        const s = g.services.get(name) || { name, qty: 0, total: 0 };
        s.qty += q;
        s.total += t;
        g.services.set(name, s);
      } else {
        const a = g.animals[r.kind] || { qty: 0, total: 0 };
        a.qty += q;
        a.total += t;
        g.animals[r.kind] = a;
      }
    });
    const list = Array.from(map.values());
    list.sort((x, y) => {
      const k = (g) => (g.account === mainAccount && g.sub === 0 ? 0 : 1);
      const s = (g) => (g.services.size ? 1 : 0);
      const d = k(x) - k(y);
      if (d !== 0) return d;
      if (x.date !== y.date) return x.date < y.date ? -1 : 1;
      return s(x) - s(y);
    });
    return list;
  }

  function groupLines(g) {
    const out = [];
    MATCH_KINDS.forEach((k) => {
      if (!k.letter) return;
      const a = g.animals[k.id];
      if (a && a.qty > 0) out.push({ label: k.label, qty: a.qty, price: a.total / a.qty, total: a.total, service: false, letter: k.letter });
    });
    g.services.forEach((s) => {
      if (s.qty > 0) out.push({ label: s.name, qty: s.qty, price: s.total / s.qty, total: s.total, service: true });
    });
    return out;
  }

  // نفس صيغة الباك-إند: الحيوانات «شراء 4 خـ * 78»، والخدمات نص الملاحظات زي ما هو
  function groupNotes(g) {
    const animals = [];
    const services = [];
    groupLines(g).forEach((l) => {
      if (l.service) services.push(l.label);
      else animals.push(mNum(l.qty) + ' ' + l.letter + ' * ' + mThousands(l.price));
    });
    const head = animals.length ? 'شراء ' + animals.join(' + ') : '';
    const tail = services.join(' + ');
    if (!head) return tail;
    return tail ? head + ' + ' + tail : head;
  }

  function saleCount() {
    return days.filter(
      (d) => d.on && mParse(d.sheepText) + mParse(d.goatsText) + mParse(d.cowsText) + mParse(d.riceText) > 0
    ).length;
  }

  const fileTotal = rows.reduce((s, r) => s + (r.carry ? 0 : mParse(r.totalText)), 0);
  const confirmBtn = button('تأكيد الاستيراد', 'primary', async () => {
    const chosen = rows.filter((r) => r.on && !r.carry);
    const chosenDays = days.filter((d) => d.on);
    const chosenChanged = changedDays.filter((c) => c.on && c.hasLines).map((c) => c.key);
    if (!chosen.length && !chosenDays.length && !chosenChanged.length) {
      err.textContent = 'اختر سطرًا واحدًا على الأقل';
      return;
    }
    if (!treasuryList.length) {
      err.textContent = 'لا توجد خزينة في البرنامج — أنشئ خزينة أولًا';
      return;
    }
    const lines = chosen.map((r) => ({
      key: r.key,
      date: r.date,
      origDate: r.origDate || r.date,
      kind: r.kind,
      qty: String(r.qtyText),
      price: String(r.priceText),
      total: String(r.totalText),
      note: r.note || '',
      // الحساب جاي من القايمة اللي جنب السطر نفسه (0 = الحساب الرئيسي)
      account: r.account || 0,
      sub: r.sub || 0,
    }));
    const openingLines = opening.map((o) => ({ kind: o.kind, qty: String(o.qtyText), date: o.date || '' }));
    const slaughter = chosenDays.map((d) => ({
      key: d.key,
      date: d.date,
      origDate: d.origDate || d.date,
      sheep: String(d.sheepText),
      goats: String(d.goatsText),
      cows: String(d.cowsText),
      rice: String(d.riceText),
    }));
    confirmBtn.disabled = true;
    try {
      // مفيش أي نافذة سؤال: كل حساب اتظبط جوه الشاشة قبل التأكيد.
      // صنف سطور الخدمة كمان متختار من الشاشة نفسها.
      let serviceItem = null;
      if (lines.some((l) => l.kind === 'service')) {
        serviceItem = Number(svcItemSel && svcItemSel.value) || null;
        if (!serviceItem) {
          err.textContent = 'اختر الصنف الذي تُسجَّل عليه سطور الخدمة';
          confirmBtn.disabled = false;
          return;
        }
      }
      const out = await invoke('matching_commit', {
        path: prev.path || '',
        date: prev.invoice_date || '',
        file: prev.file_name || '',
        lines,
        slaughter,
        opening: openingLines,
        serviceItem,
        treasury: Number(treasurySel.value) || null,
        changed: chosenChanged,
      });
      closeDialog();
      const first = (out.invoices || []).find((i) => i.kind === 0) || (out.invoices || [])[0];
      if (first) await openInvoiceAt(first.pos);
      setStatus(out.message || 'تم الاستيراد');
    } catch (e) {
      confirmBtn.disabled = false;
      err.textContent = typeof e === 'string' ? e : (e && e.message) || String(e);
    }
  });

  function refresh() {
    // اسم الفاتورة اللي كل سطر بيروح لها
    invCells.forEach(({ r, span }) => {
      if (r.carry || !r.on) {
        span.textContent = r.carry ? 'رصيد افتتاحي' : 'غير مُدرج';
        span.className = 'imp-inv muted';
        return;
      }
      const acc = r.account || mainAccount;
      const sub = r.sub || 0;
      span.textContent = isoToDmy(r.date) + ' — ' + accountLabel(acc, sub);
      span.className = 'imp-inv';
    });
    // سطر الخدمة: يومه + الحساب (زي سطور الشراء)
    svcCells.forEach(({ g, span }) => {
      if (!g.on) {
        span.textContent = 'غير مُدرج';
        span.className = 'imp-inv muted';
        return;
      }
      span.textContent = isoToDmy(g.date) + ' — ' + accountLabel(g.account || mainAccount, g.sub || 0);
      span.className = 'imp-inv';
    });
    planBody.textContent = '';
    const groups = buildGroups();
    let invoiceTotal = 0;
    let lineCountAll = 0;
    const shown = 5;
    groups.forEach((g, gi) => {
      const lines = groupLines(g);
      if (!lines.length) return;
      lineCountAll += lines.length;
      lines.forEach((l) => (invoiceTotal += l.total));
      if (gi >= shown) return;
      const gh = document.createElement('div');
      gh.className = 'imp-plan-group';
      gh.textContent = isoToDmy(g.date) + ' — ' + accountLabel(g.account, g.sub);
      planBody.appendChild(gh);
      lines.forEach((l) => {
        const line = document.createElement('div');
        line.className = 'imp-plan-row';
        const name = document.createElement('span');
        name.className = 'imp-plan-name';
        name.textContent = l.label;
        const q = document.createElement('span');
        q.textContent = mNum(l.qty);
        const p = document.createElement('span');
        p.textContent = mMoney(l.price);
        const t = document.createElement('span');
        t.className = 'imp-plan-total';
        t.textContent = mMoney(l.total);
        line.append(name, q, p, t);
        planBody.appendChild(line);
      });
    });
    if (groups.length > shown) {
      const more = document.createElement('div');
      more.className = 'imp-small';
      more.textContent = '… و' + (groups.length - shown) + ' فاتورة أخرى';
      planBody.appendChild(more);
    }
    if (!lineCountAll && !saleCount()) {
      const empty = document.createElement('div');
      empty.className = 'imp-small';
      empty.textContent = 'لا توجد سطور مختارة';
      planBody.appendChild(empty);
    }

    lineTotal.textContent = '';
    const ltLabel = document.createElement('span');
    ltLabel.textContent = 'إجمالي فواتير الشراء';
    const ltValue = document.createElement('b');
    ltValue.textContent = mMoney(invoiceTotal);
    lineTotal.append(ltLabel, ltValue);

    let counts =
      'فواتير شراء: ' +
      groups.filter((g) => groupLines(g).length).length +
      ' • بنود: ' +
      lineCountAll +
      ' • فواتير بيع (ذبح، صفر): ' +
      saleCount();
    // أيام قديمة معلّمة: الفرق بيتضاف كفاتورة تعديل لوحده (غير مُدرج في إجمالي الفواتير اللي فوق)
    const changedChecked = changedDays.filter((c) => c.on);
    if (changedChecked.length) {
      const adjMoney = changedChecked.reduce((sum, c) => sum + mParse(c.diffTotalText), 0);
      counts += ' • فواتير تعديل: ' + changedChecked.length + ' بإجمالي ' + mMoney(adjMoney);
    }
    lineCount.textContent = counts;

    const diff = invoiceTotal - fileTotal;
    const same = Math.abs(diff) < 0.005;
    check.textContent = '';
    const cLabel = document.createElement('span');
    cLabel.textContent = 'مجموع إجماليات matching: ' + mMoney(fileTotal) + ' • ';
    const cValue = document.createElement('b');
    cValue.textContent = same ? 'مطابق ✓' : 'الفرق: ' + mMoney(diff);
    cValue.className = same ? 'ok' : 'bad';
    check.append(cLabel, cValue);

    const firstGroup = groups.find((g) => groupLines(g).length);
    notesValue.textContent = firstGroup ? groupNotes(firstGroup) : '—';
    confirmBtn.disabled =
      (!lineCountAll && !saleCount() && !changedDays.some((c) => c.on)) ||
      !prev.main_account ||
      !treasuryList.length;
  }

  if (!prev.main_account) {
    err.textContent = 'لا يوجد حساب رئيسي في البرنامج — اضبط «الحساب الرئيسي» من تبويب البيانات الأساسية.';
  }

  actions.append(button('إلغاء', '', closeDialog), confirmBtn);
  refresh();
}

