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
  const content = document.createElement('div');
  content.className = 'imp-content';
  box.insertBefore(content, err.nextSibling);

  const mainAccount = prev.main_account_id || 0;
  const treasuryList = prev.treasury_list || [];
  const defaultTreasury = prev.treasury_id || (treasuryList.length ? treasuryList[0].id : 0);
  const nextNo = prev.next_no || 1;
  const saleNextNo = prev.sale_next_no || 1;

  // كل سطر: قيم الملف + حساب وخزينة ورقم فاتورة لكل سطر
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
    treasury: defaultTreasury,
    no: 0,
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
    riceText: d.rice ? mNum(d.rice) : '',
    no: 0,
    on: true,
  }));

  // ---------- سطر واحد فوق: الملف + آخر استيراد + العدادات ----------
  const meta = document.createElement('div');
  meta.className = 'imp-meta';
  const addMeta = (text, cls) => {
    const s = document.createElement('span');
    if (cls) s.className = cls;
    s.textContent = text;
    meta.appendChild(s);
    return s;
  };
  addMeta(prev.file_name || 'hesabat_data.json', 'imp-file');
  addMeta(prev.last_import ? 'آخر استيراد ' + prev.last_import : 'أول استيراد', 'imp-last');
  const counters = addMeta(
    'جديد ' + (prev.new_days || 0) +
      ' • قديم ' + (prev.ignored_days || 0) +
      ' • ذبح ' + (prev.slaughter || []).length +
      ' • تجاهل ' + ((prev.ignored_slaughter || 0) + (prev.skipped_rows || 0)),
    'imp-counts'
  );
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
      ' — الاستيراد لا ينشئ أصنافًا جديدة.';
    content.appendChild(ni);
  }

  // ---------- زر واحد: خيارات الدفع والتقسيم ----------
  const optBar = document.createElement('div');
  optBar.className = 'imp-opts';
  const optBtn = document.createElement('button');
  optBtn.type = 'button';
  optBtn.className = 'imp-opts-btn';
  optBtn.innerHTML = 'خيارات الدفع والتقسيم <span class="chev">⌄</span>';
  const optMenu = document.createElement('div');
  optMenu.className = 'imp-opts-menu';
  optMenu.hidden = true;
  const optItem = (label, value) => {
    const d = document.createElement('div');
    d.className = 'imp-opts-item';
    const l = document.createElement('span');
    l.textContent = label;
    const v = document.createElement('b');
    v.textContent = value;
    d.append(l, v);
    optMenu.appendChild(d);
  };
  optItem('طريقة الدفع', 'نقدي');
  optItem('التقسيم', 'فاتورة لكل يوم + حساب + خزينة');
  optBtn.addEventListener('click', () => {
    optMenu.hidden = !optMenu.hidden;
  });
  optBar.append(optBtn, optMenu);
  content.appendChild(optBar);

  // ---------- قوايم الحساب والخزينة ----------
  const accSelects = [];
  function fillAccSelect(sel, account, sub) {
    const accounts = (invState.lists && invState.lists.accounts) || [];
    sel.textContent = '';
    accounts.forEach((a) => {
      const o = document.createElement('option');
      o.value = a.id + ':0';
      o.textContent = a.name;
      sel.appendChild(o);
      (a.subs || []).forEach((sb) => {
        const os = document.createElement('option');
        os.value = a.id + ':' + sb.id;
        os.textContent = a.name + ' / ' + sb.name;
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
  function treasuryPicker(state, onChange) {
    const sel = document.createElement('select');
    sel.className = 'imp-tre-sel';
    treasuryList.forEach((t) => {
      const o = document.createElement('option');
      o.value = String(t.id);
      o.textContent = t.name;
      sel.appendChild(o);
    });
    sel.value = String(state.treasury || defaultTreasury);
    sel.addEventListener('change', () => {
      state.treasury = Number(sel.value) || 0;
      if (onChange) onChange();
    });
    return sel;
  }

  // ---------- جدول واحد لكل سطور الشراء (ماشية + خدمات) ----------
  const buy = impTable([
    { text: 'استيراد', cls: 'c-on' },
    { text: 'التاريخ' },
    { text: 'رقم الفاتورة' },
    { text: 'التاجر' },
    { text: 'النوع' },
    { text: 'الكمية', cls: 'c-num' },
    { text: 'السعر', cls: 'c-num' },
    { text: 'الإجمالي', cls: 'c-num' },
    { text: 'الحساب' },
    { text: 'الخزينة' },
    { text: 'الملاحظات' },
  ]);
  content.appendChild(buy.scroll);

  const noInputs = [];
  rows.forEach((r) => {
    const tr = document.createElement('tr');
    if (r.carry) tr.className = 'carry';

    const tdOn = document.createElement('td');
    tdOn.className = 'c-on';
    const cb = document.createElement('input');
    cb.type = 'checkbox';
    cb.checked = r.on;
    cb.disabled = r.carry;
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
    const applyDate = () => {
      tidyInput(dateInput);
      r.date = isoOf(dateInput);
      refresh();
    };
    dateInput.addEventListener('blur', applyDate);
    dateInput.addEventListener('change', applyDate);
    tdDate.appendChild(dateInput);
    attachDatePicker(dateInput);

    // رقم الفاتورة: بيتحسب تلقائي من (اليوم + الحساب + الخزينة)، والمستخدم يقدر يكتب
    const tdNo = document.createElement('td');
    const noInput = document.createElement('input');
    noInput.type = 'text';
    noInput.className = 'imp-ino';
    noInput.inputMode = 'numeric';
    noInput.value = '';
    noInput.addEventListener('change', () => {
      const want = Number(String(noInput.value).replace(/[^\d]/g, '')) || 0;
      if (want && applyManualNo(r, want)) return;
      err.textContent = want ? err.textContent : '';
      refresh();
    });
    tdNo.appendChild(noInput);
    noInputs.push({ r, input: noInput, tr });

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
      // بند الخدمة بيفضل خدمة — التغيير بيتم من الملف نفسه
      if (r.kind === 'service') kindSel.disabled = true;
      else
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

    const tdAcc = document.createElement('td');
    tdAcc.className = 'imp-acc';
    if (r.carry) {
      const sp = document.createElement('span');
      sp.className = 'imp-acc-fixed';
      sp.textContent = '—';
      tdAcc.appendChild(sp);
    } else {
      tdAcc.appendChild(accPicker(r, refresh));
    }

    const tdTre = document.createElement('td');
    tdTre.className = 'imp-tre';
    if (r.carry) {
      const sp = document.createElement('span');
      sp.className = 'imp-acc-fixed';
      sp.textContent = '—';
      tdTre.appendChild(sp);
    } else {
      tdTre.appendChild(treasuryPicker(r, refresh));
    }

    const tdNote = document.createElement('td');
    const noteInput = document.createElement('input');
    noteInput.type = 'text';
    noteInput.className = 'imp-note';
    noteInput.value = r.note;
    noteInput.readOnly = true;
    noteInput.title = 'ملاحظات السطر من matching — قابلة للتحديد';
    tdNote.appendChild(noteInput);

    tr.append(tdOn, tdDate, tdNo, tdWho, tdKind, qty.td, price.td, total.td, tdAcc, tdTre, tdNote);
    if (r.carry) tr.classList.add('off');
    buy.tbody.appendChild(tr);
  });

  // ---------- الرصيد الافتتاحي للمخزون (قسم منفصل زي ما هو) ----------
  if (opening.length) {
    content.appendChild(
      impSection('الرصيد الافتتاحي للمخزون', 'من سطور الترحيل — يُسجَّل على الصنف لا كفاتورة شراء')
    );
    const obox = document.createElement('div');
    obox.className = 'imp-opening';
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
      obox.appendChild(f);
    });
    content.appendChild(obox);
  }

  // ---------- الذبح اليومي: رقم فاتورة + ملاحظات ----------
  const dayNos = [];
  const dayNotes = [];
  if (days.length) {
    content.appendChild(impSection('الذبح اليومي — كم بلغ الرز في كل يوم؟'));
    const sale = impTable([
      { text: 'استيراد', cls: 'c-on' },
      { text: 'التاريخ' },
      { text: 'رقم الفاتورة' },
      { text: 'خروف', cls: 'c-num' },
      { text: 'معز', cls: 'c-num' },
      { text: 'أبقار', cls: 'c-num' },
      { text: 'الرز', cls: 'c-num' },
      { text: 'الملاحظات' },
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
      const applyDate = () => {
        tidyInput(dateInput);
        d.date = isoOf(dateInput);
        refresh();
      };
      dateInput.addEventListener('blur', applyDate);
      dateInput.addEventListener('change', applyDate);
      tdDate.appendChild(dateInput);
      attachDatePicker(dateInput);

      const tdNo = document.createElement('td');
      const noInput = document.createElement('input');
      noInput.type = 'text';
      noInput.className = 'imp-ino';
      noInput.inputMode = 'numeric';
      noInput.addEventListener('change', () => {
        const want = Number(String(noInput.value).replace(/[^\d]/g, '')) || 0;
        if (want) applyManualDayNo(d, want);
        refresh();
      });
      tdNo.appendChild(noInput);
      dayNos.push({ d, input: noInput });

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

      const tdNote = document.createElement('td');
      const noteInput = document.createElement('input');
      noteInput.type = 'text';
      noteInput.className = 'imp-note';
      noteInput.readOnly = true;
      tdNote.appendChild(noteInput);
      dayNotes.push({ d, input: noteInput });

      tr.append(
        tdOn,
        tdDate,
        tdNo,
        cell('sheepText', d.sheepText),
        cell('goatsText', d.goatsText),
        cell('cowsText', d.cowsText),
        cell('riceText', d.riceText, 'كم الرز؟'),
        tdNote
      );
      sale.tbody.appendChild(tr);
    });
  }

  // ---------- أيام قديمة تغيّرت (قسم منفصل زي ما هو) ----------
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
      impSection('أيام قديمة تغيّرت', 'سُبق استيرادها وتغيّرت أرقامها في matching — حدد إن أردت إضافة الفرق فقط')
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

  // ---------- شريط واحد تحت الجدول ----------
  const sumBar = document.createElement('div');
  sumBar.className = 'imp-sum';
  const sumCount = document.createElement('span');
  sumCount.className = 'imp-sum-count';
  const sumTotal = document.createElement('b');
  sumTotal.className = 'imp-sum-total';
  const sumDiff = document.createElement('span');
  sumDiff.className = 'imp-sum-diff';
  sumBar.append(sumCount, sumTotal, sumDiff);
  content.appendChild(sumBar);

  // ---------- تجميع زي sahl_core: (اليوم + الحساب + الخزينة) = فاتورة ----------
  let groups = [];
  function buildGroups() {
    const map = new Map();
    rows.forEach((r) => {
      if (!r.on || r.carry) return;
      const q = mParse(r.qtyText);
      if (!(q > 0)) return;
      const t = String(r.totalText).trim() === '' ? q * mParse(r.priceText) : mParse(r.totalText);
      const acc = r.account || mainAccount;
      const sub = r.sub || 0;
      const tre = r.treasury || defaultTreasury;
      const key = r.date + '|' + acc + ':' + sub + '|' + tre;
      let g = map.get(key);
      if (!g) {
        g = { date: r.date, account: acc, sub, treasury: tre, total: 0, count: 0, no: 0 };
        map.set(key, g);
      }
      g.rows = g.rows || [];
      g.rows.push(r);
      g.total += t;
      g.count += 1;
    });
    groups = Array.from(map.values());
    groups.sort((a, b) => {
      if (a.date !== b.date) return a.date < b.date ? -1 : 1;
      if (a.account !== b.account) return a.account - b.account;
      return a.treasury - b.treasury;
    });
    groups.forEach((g, i) => {
      g.auto = nextNo + i;
      g.no = g.auto;
    });
    // السطور اللي في نفس المجموعة بتاخد رقم المجموعة
    rows.forEach((r) => {
      const g = groups.find(
        (x) =>
          x.date === r.date &&
          x.account === (r.account || mainAccount) &&
          x.sub === (r.sub || 0) &&
          x.treasury === (r.treasury || defaultTreasury)
      );
      r.no = g && r.on && !r.carry ? g.no : 0;
    });
    // أرقام فواتير الذبح سلسلة تانية
    days.forEach((d, i) => {
      d.no = d.on ? saleNextNo + i : 0;
    });
  }

  // تعديل رقم الفاتورة يدويًا: لازم يفضل الترقيم متتالي بدون فجوات
  function applyManualNo(r, want) {
    buildGroups();
    const target = groups.find(
      (x) =>
        x.date === r.date &&
        x.account === (r.account || mainAccount) &&
        x.sub === (r.sub || 0) &&
        x.treasury === (r.treasury || defaultTreasury)
    );
    if (!target) return false;
    const current = target.auto;
    if (want === current) return true;
    // مسموح بس لو الرقم بيحافظ على التتابع (كل الأرقام تفضل متتالية من أول رقم متاح)
    const shift = want - current;
    const proposed = groups.map((g) => g.auto + shift);
    const sorted = proposed.slice().sort((a, b) => a - b);
    const ok = sorted.every((v, i) => v === nextNo + i) && want >= nextNo;
    if (!ok) {
      err.textContent =
        'ترقيم فواتير الشراء لازم يكون متتالي بدون فجوات ويبدأ من ' + nextNo + ' — الرقم ' + want + ' مش ممكن.';
      return false;
    }
    groups.forEach((g) => {
      g.no = g.auto + shift;
    });
    groups.forEach((g) => {
      g.rows.forEach((x) => {
        x.no = g.no;
      });
    });
    err.textContent = '';
    return true;
  }

  function applyManualDayNo(d, want) {
    const current = d.no || saleNextNo + days.indexOf(d);
    const shift = want - current;
    const proposed = days.filter((x) => x.on).map((x, i) => saleNextNo + i + shift);
    const sorted = proposed.slice().sort((a, b) => a - b);
    const ok = sorted.every((v, i) => v === saleNextNo + i) && want >= saleNextNo;
    if (!ok) {
      err.textContent = 'ترقيم فواتير البيع لازم يكون متتالي بدون فجوات ويبدأ من ' + saleNextNo + '.';
      return false;
    }
    days.filter((x) => x.on).forEach((x, i) => {
      x.no = saleNextNo + i + shift;
    });
    err.textContent = '';
    return true;
  }

  function slaughterNote(d) {
    const parts = [];
    const n = (t) => mParse(t) || 0;
    if (n(d.sheepText) > 0) parts.push(mNum(n(d.sheepText)) + ' خـ');
    if (n(d.goatsText) > 0) parts.push(mNum(n(d.goatsText)) + ' مـ');
    if (n(d.cowsText) > 0) parts.push(mNum(n(d.cowsText)) + ' بـ');
    const verb = parts.length ? 'ذبح' : 'توزيع';
    if (n(d.riceText) > 0) parts.push(mNum(n(d.riceText)) + 'ك أرز');
    return parts.length ? verb + ' ' + parts.join(' + ') : '';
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
      account: r.account || 0,
      sub: r.sub || 0,
      treasury: r.treasury || 0,
      no: r.no || 0,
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
      no: d.no || 0,
    }));
    confirmBtn.disabled = true;
    try {
      const out = await invoke('matching_commit', {
        path: prev.path || '',
        date: prev.invoice_date || '',
        file: prev.file_name || '',
        lines,
        slaughter,
        opening: openingLines,
        serviceItem: null,
        treasury: defaultTreasury || null,
        changed: chosenChanged,
      });
      closeDialog();
      // بعد التأكيد: مفيش فتح فاتورة — بنروح تبويب الخزينة والفترة تبقى أول وآخر يوم مستورد
      const dates = lines
        .map((l) => l.date)
        .concat(slaughter.map((d) => d.date))
        .filter(Boolean)
        .sort();
      if (dates.length) {
        setDateField('st-from', dates[0]);
        setDateField('st-to', dates[dates.length - 1]);
      }
      await showTab(2);
      setStatus(out.message || 'تم الاستيراد');
    } catch (e) {
      confirmBtn.disabled = false;
      err.textContent = typeof e === 'string' ? e : (e && e.message) || String(e);
    }
  });

  function refresh() {
    buildGroups();
    // رقم كل سطر = رقم فاتورته
    noInputs.forEach(({ r, input, tr }) => {
      const on = r.on && !r.carry && r.no > 0;
      input.value = on ? String(r.no) : '—';
      input.disabled = !on;
      tr.classList.toggle('off', !(r.on || r.carry));
    });
    dayNos.forEach(({ d, input }) => {
      input.value = d.on ? String(d.no) : '—';
      input.disabled = !d.on;
    });
    dayNotes.forEach(({ d, input }) => {
      input.value = slaughterNote(d);
    });

    const invoiceTotal = groups.reduce((s, g) => s + g.total, 0);
    sumCount.textContent = groups.length + (groups.length === 1 ? ' فاتورة' : ' فواتير');
    sumTotal.textContent = mMoney(invoiceTotal);
    const diff = invoiceTotal - fileTotal;
    const same = Math.abs(diff) < 0.005;
    sumDiff.textContent = same ? '✓ مطابق' : 'الفرق: ' + mMoney(diff);
    sumDiff.className = 'imp-sum-diff ' + (same ? 'ok' : 'bad');

    confirmBtn.disabled =
      (!groups.length && !saleCount() && !changedDays.some((c) => c.on)) ||
      !prev.main_account ||
      !treasuryList.length;
  }

  if (!prev.main_account) {
    err.textContent = 'لا يوجد حساب رئيسي في البرنامج — اضبط «الحساب الرئيسي» من تبويب البيانات الأساسية.';
  }

  actions.append(button('إلغاء', '', closeDialog), confirmBtn);
  refresh();
}
