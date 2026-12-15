// سهل — الاستيراد من matching.
// نقرا ملف matching (hesabat_data.json)، نعرض السطور الجديدة من آخر استيراد بس،
// كل القيم قابلة للتعديل، وبعد التأكيد sahl_core بيكوّن الفواتير.
// القواعد: فاتورة لكل يوم على حدة (اليوم + الحساب = فاتورة)، والماشية على الحساب
// الرئيسي، والخدمات على الحساب اللي يتختار، والذبح بيتحوّل فواتير بيع بسعر زيرو.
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
function accountSelect(account, sub, onChange) {
  const sel = document.createElement('select');
  ((invState.lists || {}).accounts || []).forEach((a) => {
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
  sel.value = account + ':' + (sub || 0);
  sel.addEventListener('change', () => {
    const parts = sel.value.split(':');
    onChange(Number(parts[0]), Number(parts[1]));
  });
  return sel;
}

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

// أول استيراد والداتابيز فاضية: كل اللي في الملف بيتحوّل رصيد افتتاحي كميات بس.
// مفيش فواتير، ولا أسعار، ولا حركة خزينة، والرصيد بيتسجل على الحساب الرئيسي.
function openOpeningDialog(prev) {
  const { box, err, actions } = dialogShell('استيراد أول من matching — رصيد افتتاحي');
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
  addMeta('أيام الملف: ' + (prev.opening_days || 0) + ' يوم — هتتسجل مستوردة');
  addMeta('الحساب الرئيسي: ' + (prev.main_account || 'مش معلّم — علّم عليه من تبويب الحسابات'));
  addMeta('مفيش فواتير هتتكوّن');
  content.appendChild(meta);

  const hint = document.createElement('div');
  hint.className = 'imp-hint';
  hint.textContent =
    'الحيوانات بتتقرا من الملف (المشتريات − الذبح). الرز والمصاحف مش موجودين في matching، اكتب كميتهم انت. أرصدة الخزائن جاية من صفحة الملخص، وكل واحد تقدر تغيّر الخزينة اللي هيروح لها.';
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
      ? 'مش في matching — اكتبها انت'
      : (r.existing ? 'من الملف — موجود' : 'من الملف — هيتضاف');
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
  trHint.textContent = 'من صفحة الملخص في matching — غيّر الخزينة لو حبيت';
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
    none.textContent = '— اختار خزينة —';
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
      err.textContent = 'اكتب كمية ' + missing.map(({ r }) => r.label).join(' و') + ' (اكتب 0 لو مفيش)';
      return;
    }
    const noTr = trInputs.filter(({ t, inp }) => mParse(inp.value) !== 0 && !t.treasury);
    if (noTr.length) {
      err.textContent = 'اختار الخزينة اللي مبلغ «' + noTr.map(({ t }) => t.label).join('» و«') + '» هيتسجل عليها';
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

// ====================== نافذة المراجعة ======================

function openMatchingDialog(prev) {
  if (prev && prev.first_import) {
    openOpeningDialog(prev);
    return;
  }
  const { box, err, actions } = dialogShell('استيراد من matching');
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
  addMeta(prev.last_import ? 'آخر استيراد: ' + prev.last_import : 'أول استيراد — مفيش أيام محفوظة قبل كده');
  addMeta('أيام شراء جديدة: ' + (prev.new_days || 0) + ' يوم — ' + rows.length + ' سطر');
  if (days.length) addMeta('أيام ذبح جديدة: ' + days.length);
  if (prev.ignored_days) addMeta('أيام شراء قديمة اتجاهلت: ' + prev.ignored_days);
  if (prev.ignored_slaughter) addMeta('أيام ذبح قديمة اتجاهلت: ' + prev.ignored_slaughter);
  if (prev.skipped_rows) addMeta('سطور فاضية اتخطّت: ' + prev.skipped_rows);
  content.appendChild(meta);

  if (!rows.length && !days.length && !opening.length) {
    const none = document.createElement('div');
    none.className = 'imp-none';
    none.textContent = prev.last_import
      ? 'مفيش أيام جديدة من آخر استيراد (' + prev.last_import + '). أي يوم اتستورد قبل كده بيتجاهل بالكامل.'
      : 'الملف مفيهوش سطور تستورد.';
    content.appendChild(none);
    actions.append(button('تمام', 'primary', closeDialog));
    return;
  }

  if ((prev.new_items || []).length) {
    const ni = document.createElement('div');
    ni.className = 'imp-hint';
    ni.textContent = 'هيتضاف أصناف جديدة: ' + prev.new_items.join('، ');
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
    mk('الحساب', prev.main_account || 'مفيش حساب رئيسي'),
    mk('الدفع', 'نقدي'),
    mk('الخزينة', prev.treasury || 'مفيش خزينة'),
    mk('التقسيم', 'فاتورة لكل يوم')
  );
  head.appendChild(who);
  content.appendChild(head);

  // ---------- جدول سطور الشراء ----------
  content.appendChild(impSection('سطور الشراء الجديدة', 'علّم السطور اللي تدخل، وكل قيمة قابلة للتعديل'));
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
  content.appendChild(buy.scroll);

  rows.forEach((r) => {
    const tr = document.createElement('tr');
    if (r.carry) tr.className = 'carry';

    const tdOn = document.createElement('td');
    tdOn.className = 'c-on';
    const cb = document.createElement('input');
    cb.type = 'checkbox';
    cb.checked = r.on;
    cb.disabled = r.carry;
    cb.title = r.carry ? 'رصيد افتتاحي: بيتسجل في الحساب مش في فاتورة شراء' : 'علّم لو عايز السطر يدخل الفاتورة';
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
        fillAccountCell();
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

    // الحساب: الخدمة بس هي اللي بتختار حسابها، والماشية على الحساب الرئيسي
    const tdAcc = document.createElement('td');
    tdAcc.className = 'imp-acc';
    function fillAccountCell() {
      tdAcc.textContent = '';
      if (r.kind === 'service' && !r.carry) {
        tdAcc.appendChild(
          accountSelect(r.account, r.sub, (acc, sub) => {
            r.account = acc;
            r.sub = sub;
            refresh();
          })
        );
      } else {
        const s = document.createElement('span');
        s.className = 'imp-acc-fixed';
        s.textContent = r.carry ? '—' : accountLabel(mainAccount, 0);
        tdAcc.appendChild(s);
      }
    }
    fillAccountCell();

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
    noteInput.title = 'اسم الخدمة اللي جاي من matching';
    noteInput.addEventListener('input', () => {
      r.note = noteInput.value;
      refresh();
    });
    tdNote.appendChild(noteInput);

    tr.append(tdOn, tdDate, tdWho, tdKind, qty.td, price.td, total.td, tdAcc, tdInv, tdNote);
    buy.tbody.appendChild(tr);
  });

  // ---------- الرصيد الافتتاحي للمخزون ----------
  if (opening.length) {
    content.appendChild(
      impSection('الرصيد الافتتاحي للمخزون', 'من سطور الترحيل — بيتسجل على الصنف مش كفاتورة شراء')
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
      impSection('الذبح اليومي — طلعت كام رز في كل يوم؟', 'فاتورة بيع لكل يوم، الحيوانات + الرز، كلها بسعر زيرو')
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
        cell('riceText', d.riceText, 'كام رز؟')
      );
      sale.tbody.appendChild(tr);
    });
  }

  // ---------- ملخص الفواتير ----------
  const plan = document.createElement('div');
  plan.className = 'imp-plan';
  const planLines = document.createElement('div');
  planLines.className = 'imp-plan-lines';
  const planHead = document.createElement('div');
  planHead.className = 'imp-plan-head';
  planHead.textContent = 'الفواتير اللي هتتكون';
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
      const key = r.date + '|' + acc + ':' + sub;
      if (!map.has(key)) map.set(key, { date: r.date, account: acc, sub, animals: {}, services: new Map() });
      const g = map.get(key);
      if (isService) {
        const name = String(r.note || '').trim() || 'خدمات';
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
      const d = k(x) - k(y);
      return d !== 0 ? d : x.date < y.date ? -1 : x.date > y.date ? 1 : 0;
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

  function groupNotes(g) {
    const parts = [];
    groupLines(g).forEach((l) => {
      if (l.service) {
        parts.push((Math.abs(l.qty - 1) > 1e-9 ? mNum(l.qty) + ' ' : '') + l.label + ' * ' + mThousands(l.price));
      } else {
        parts.push(mNum(l.qty) + ' ' + l.letter + ' * ' + mThousands(l.price));
      }
    });
    return parts.length ? 'شراء ' + parts.join(' + ') : '';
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
    if (!chosen.length && !chosenDays.length) {
      err.textContent = 'اختار سطر واحد على الأقل';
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
      account: r.kind === 'service' ? r.account || 0 : 0,
      sub: r.kind === 'service' ? r.sub || 0 : 0,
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
      const out = await invoke('matching_commit', {
        date: prev.invoice_date || '',
        file: prev.file_name || '',
        lines,
        slaughter,
        opening: openingLines,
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
        span.textContent = r.carry ? 'رصيد افتتاحي' : 'مش داخل';
        span.className = 'imp-inv muted';
        return;
      }
      const acc = r.kind === 'service' ? r.account || mainAccount : mainAccount;
      const sub = r.kind === 'service' ? r.sub || 0 : 0;
      span.textContent = isoToDmy(r.date) + ' — ' + accountLabel(acc, sub);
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
      more.textContent = '… و' + (groups.length - shown) + ' فاتورة كمان';
      planBody.appendChild(more);
    }
    if (!lineCountAll && !saleCount()) {
      const empty = document.createElement('div');
      empty.className = 'imp-small';
      empty.textContent = 'مفيش سطور مختارة';
      planBody.appendChild(empty);
    }

    lineTotal.textContent = '';
    const ltLabel = document.createElement('span');
    ltLabel.textContent = 'إجمالي فواتير الشراء';
    const ltValue = document.createElement('b');
    ltValue.textContent = mMoney(invoiceTotal);
    lineTotal.append(ltLabel, ltValue);

    lineCount.textContent =
      'فواتير شراء: ' +
      groups.filter((g) => groupLines(g).length).length +
      ' • بنود: ' +
      lineCountAll +
      ' • فواتير بيع (ذبح، زيرو): ' +
      saleCount();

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
    confirmBtn.disabled = (!lineCountAll && !saleCount()) || !prev.main_account;
  }

  if (!prev.main_account) {
    err.textContent = 'مفيش حساب رئيسي في البرنامج — ظبط «الحساب الرئيس» من تبويب الأصناف والحسابات والخزائن.';
  }

  actions.append(button('إلغاء', '', closeDialog), confirmBtn);
  refresh();
}

