// بسيط — التبويب الثالث: الخزينة (كشف الحركة).
// الحسابات في baseet_core؛ الملف ده عرض وتفاعل فقط.

const stState = { dto: null, lists: null };

function stFill() {
  const sel = el('st-treasury');
  const keep = sel.value;
  sel.textContent = '';
  const all = document.createElement('option');
  all.value = '0';
  all.textContent = 'كل الخزائن';
  sel.appendChild(all);
  (stState.lists.treasuries || []).forEach((t) => {
    const o = document.createElement('option');
    o.value = String(t.id);
    o.textContent = t.name;
    sel.appendChild(o);
  });
  if (keep) sel.value = keep;
}

// كل مرة تفتح التاب: الخانتين على تاريخ اليوم (نفس اليوم)، ولو عايز مدى تاني يغيّره بنفسه
function stDefaults() {
  const today = todayIso();
  setDateField('st-from', today);
  setDateField('st-to', today);
  linkDateRange('st-from', 'st-to');
}

async function openTreasury() {
  try {
    await freshLists(); // حسابات وخزائن محدّثة كل مرة
    stFill();
    stDefaults();
    await loadStatement();
  } catch (e) {
    showError(e);
  }
}

async function loadStatement() {
  const tid = Number(el('st-treasury').value || 0);
  const from = getDateField('st-from');
  const to = getDateField('st-to');
  try {
    const dto = await invoke('statement', { tid, from, to });
    renderStatement(dto);
    setStatus('');
  } catch (e) {
    showError(e);
  }
}

function renderStatement(dto) {
  stState.dto = dto;
  setDateField('st-from', dto.from);
  setDateField('st-to', dto.to);
  // سطر واحد تحت الجدول على الشمال: عدد الحركات | الرصيد الختامي
  // الرقم في عنصر LTR معزول عشان السالب يظهر صح (-36,450)
  const foot = el('st-foot');
  if (foot) {
    foot.textContent = '';
    const count = (dto.rows || []).filter((r) => !(r.inv === -1 && r.tx === -1)).length;
    const parts = String(dto.summary || '').split('الرصيد الختامي:');
    const label = document.createElement('span');
    label.textContent = 'عدد الحركات: ' + count + '   |   الرصيد الختامي: ';
    const num = document.createElement('bdi');
    num.setAttribute('dir', 'ltr');
    const balText = (parts[1] || '').trim() || '0';
    num.textContent = balText;
    num.className = balText.indexOf('-') === 0 ? 'neg' : '';
    foot.append(label, num);
  }
  const body = el('st-rows');
  body.textContent = '';
  dto.rows.forEach((r) => {
    const tr = document.createElement('tr');
    const isOpening = r.inv === -1 && r.tx === -1;
    if (isOpening) tr.className = 'opening';
    const cells = [String(r.serial), r.movement, r.date, r.income, r.outgo, r.balance, r.account, r.notes];
    cells.forEach((value, i) => {
      const td = document.createElement('td');
      td.textContent = value || '';
      if (i === 0 || (i >= 3 && i <= 5)) {
        td.className = 'c-num';
        if (String(value || '').indexOf('-') >= 0) td.className = 'c-num neg';
      }
      else if (i === 1) td.className = 'c-item';
      else if (i === 2) td.className = 'c-date';
      else if (i === 6) td.className = 'c-acc';
      else if (i === 7) td.className = 'c-notes';
      // التحديد زي حركة المخزن: السطر أزرق فاتح والخانة اللي اتحددت أزرق أغمق
      td.classList.add('pickable');
      td.addEventListener('click', () => {
        body.querySelectorAll('td.picked').forEach((x) => x.classList.remove('picked'));
        body.querySelectorAll('tr.sel-row').forEach((x) => x.classList.remove('sel-row'));
        td.classList.add('picked');
        tr.classList.add('sel-row');
      });
      tr.appendChild(td);
    });
    if (r.tx !== -1) {
      tr.classList.add('clickable');
      tr.title = 'نقرة تحدد الخانة • نقرتان تفتحان الحركة';
      tr.addEventListener('dblclick', () => openTxRow(r.tx));
    } else if (typeof r.inv === 'number' && r.inv >= 0 && typeof openInvoiceAt === 'function') {
      // ضغطة واحدة تحدد الخانة، وضغطتان تفتحان الفاتورة المرتبطة بالحركة
      tr.classList.add('clickable');
      tr.title = 'نقرة تحدد الخانة • نقرتان تفتحان الفاتورة';
      tr.addEventListener('dblclick', () => openInvoiceAt(r.inv));
    }
    body.appendChild(tr);
  });
  el('st-empty').hidden = dto.rows.length > 1;
}

el('st-show').addEventListener('click', loadStatement);
el('st-export').addEventListener('click', async () => {
  try {
    const msg = await invoke('export_statement_xlsx', {
      tid: Number(el('st-treasury').value || 0),
      from: getDateField('st-from'),
      to: getDateField('st-to'),
    });
    setStatus(msg || '');
  } catch (e) {
    showError(e);
  }
});
el('st-treasury').addEventListener('change', loadStatement);

['st-from', 'st-to'].forEach((id) =>
  bindDateField(id, () => {
    linkDateRange('st-from', 'st-to');
    loadStatement();
  })
);
linkDateRange('st-from', 'st-to');

// ====================== حركات الخزينة ======================

function txFieldSelect(labelText, options, value) {
  const wrap = document.createElement('div');
  wrap.className = 'field';
  const label = document.createElement('label');
  label.textContent = labelText;
  const sel = document.createElement('select');
  options.forEach((o) => {
    const opt = document.createElement('option');
    opt.value = o.key;
    opt.textContent = o.text;
    sel.appendChild(opt);
  });
  if (value) sel.value = value;
  wrap.append(label, sel);
  return { wrap, input: sel };
}

async function openTxRow(no) {
  try {
    const d = await invoke('tx_detail', { no });
    if (!d) return setStatus('الحركة غير موجودة', true);
    if (d.kind === 'add') await txAddDialog(d);
    else if (d.kind === 'receipt' || d.kind === 'payment') {
      const v = await invoke('voucher_detail', { no });
      await voucherDialog(d.kind === 'receipt' ? 1 : 2, v);
    } else await txTransferDialog(d);
  } catch (e) {
    showError(e);
  }
}

async function txAddDialog(existing) {
  const [options, def] = await Promise.all([invoke('tx_options'), invoke('tx_defaults')]);
  const { box, err, actions } = dialogShell(existing ? 'تعديل إضافة رأس مال' : 'إضافة رأس مال');
  // الخزينة اللي المبلغ هيتضاف عليها: افتراضي خزينة البنك، ولو بنعدّل حركة قديمة نبدأ بخزينتها
  const target = txFieldSelect(
    'الخزينة',
    options,
    (existing && existing.to_key) || def.treasury_key || (options[0] && options[0].key)
  );
  const date = dateField('التاريخ', existing ? existing.date : def.date);
  const amount = field('المبلغ', existing ? existing.amount_text : '');
  const notes = field('ملاحظات', existing ? existing.notes : '');
  const frag = document.createDocumentFragment();
  frag.append(target.wrap, date.wrap, amount.wrap, notes.wrap);
  box.insertBefore(frag, err.nextSibling);

  const doDelete = async () => {
    if (!existing) return;
    const ok = await confirmDialog('حذف الحركة', 'ستُحذف الحركة من الخزينة. هل أنت متأكد؟', 'حذف');
    if (!ok) return;
    try {
      await invoke('tx_delete', { no: existing.no });
      closeDialog();
      await loadStatement();
      setStatus('تم حذف الحركة');
    } catch (e) {
      err.textContent = typeof e === 'string' ? e : e.message;
    }
  };

  if (existing) actions.append(button('حذف الحركة', 'danger', doDelete));
  actions.append(
    button('إلغاء', '', closeDialog),
    button('حفظ', 'primary', async () => {
      try {
        const msg = await invoke('tx_save_add', {
          cur: existing ? existing.no : null,
          treasury: target.input.value,
          date: isoOf(date.input),
          amount: amount.input.value,
          notes: notes.input.value,
        });
        closeDialog();
        await loadStatement();
        setStatus(msg);
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    })
  );
  amount.input.focus();
}

async function txTransferDialog(existing, preset) {
  const [options, def] = await Promise.all([invoke('tx_options'), invoke('tx_defaults')]);
  const { box, err, actions } = dialogShell(existing ? 'تعديل تحويل' : 'تحويل');
  // التحويل بين خزائن البرنامج بس. لو بنعدّل حركة قديمة طرفها حساب، بنضيف طرفها
  // للقائمة عشان تفضل ظاهرة وما تتغيّرش من غير ما المستخدم يشوفها.
  const list = options.slice();
  const keep = (key, text) => {
    if (!key || list.some((o) => o.key === key)) return;
    list.unshift({ key, text: text || key });
  };
  if (existing) {
    keep(existing.from_key, existing.from_text);
    keep(existing.to_key, existing.to_text);
  }
  // الافتراضي: من خزينة البنك إلى درج النقدية
  const fromValue =
    (existing && existing.from_key) || (preset && preset.fromKey) || def.from_key || (list[0] && list[0].key);
  let toValue =
    (existing && existing.to_key) || (preset && preset.toKey) || def.to_key || (list[1] && list[1].key);
  if (toValue === fromValue) {
    const other = list.find((o) => o.key !== fromValue);
    if (other) toValue = other.key;
  }
  const from = txFieldSelect('من', list, fromValue);
  const to = txFieldSelect('إلى', list, toValue);
  const date = dateField('التاريخ', existing ? existing.date : def.date);
  const amount = field('المبلغ', existing ? existing.amount_text : '');
  const notes = field('ملاحظات', existing ? existing.notes : '');
  const frag = document.createDocumentFragment();
  frag.append(from.wrap, to.wrap, date.wrap, amount.wrap, notes.wrap);
  box.insertBefore(frag, err.nextSibling);

  if (existing) {
    actions.append(
      button('حذف الحركة', 'danger', async () => {
        const ok = await confirmDialog('حذف الحركة', 'ستُحذف الحركة من الخزينة. هل أنت متأكد؟', 'حذف');
        if (!ok) return;
        try {
          await invoke('tx_delete', { no: existing.no });
          closeDialog();
          await loadStatement();
          setStatus('تم حذف الحركة');
        } catch (e) {
          err.textContent = typeof e === 'string' ? e : e.message;
        }
      })
    );
  }
  actions.append(
    button('إلغاء', '', closeDialog),
    button('حفظ', 'primary', async () => {
      try {
        const msg = await invoke('tx_save_transfer', {
          cur: existing ? existing.no : null,
          from: from.input.value,
          to: to.input.value,
          date: isoOf(date.input),
          amount: amount.input.value,
          notes: notes.input.value,
        });
        closeDialog();
        await loadStatement();
        if (preset && typeof preset.after === 'function') await preset.after();
        setStatus(msg);
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    })
  );
  amount.input.focus();
}

el('tx-add').addEventListener('click', () => txAddDialog(null).catch(showError));
el('tx-transfer').addEventListener('click', () => txTransferDialog(null).catch(showError));



// ====================== سند قبض / سند صرف ======================
// سند قبض: مبلغ داخل الخزينة من حساب (العميل بيدفع).
// سند صرف: مبلغ خارج من الخزينة لحساب (بنسدد للمورد أو مصروف).

const VOUCHER_ROLE = { customer: 'عميل', supplier: 'مورد', other: 'حساب' };

// قراءة مبلغ في نافذة السند بنفس قاعدة البرنامج (core/src/text.rs):
// الفاصلة فاصل آلاف بس — لازم بعدها ٣ أرقام، وأول مجموعة ١..٣ أرقام.
// أي فاصلة تانية (زي «12,5» أو «١٢،٥») بترجع null، فالرسالة بتظهر بدل ما
// الرقم يتحول في الخفا. dateDigits بتحوّل الأرقام العربية لإنجليزية الأول.
function voucherNum(text) {
  const s = dateDigits(String(text == null ? '' : text)).trim();
  if (!s || /[،]/.test(s)) return null;
  const m = /^([+-]?)(\d{1,3}(?:[,٬]\d{3})*|\d+)(?:[.٫](\d+))?$/.exec(s);
  if (!m) return null;
  const n = Number(m[2].replace(/[,٬]/g, '') + (m[3] !== undefined ? '.' + m[3] : ''));
  if (!Number.isFinite(n)) return null;
  return m[1] === '-' ? -n : n;
}

// اختيار نقدي / بنك جوه نافذة السند
function voucherRadio(labelText, options, value) {
  const wrap = document.createElement('div');
  wrap.className = 'field';
  const label = document.createElement('label');
  label.textContent = labelText;
  const radios = document.createElement('div');
  radios.className = 'radios';
  options.forEach((o) => {
    const l = document.createElement('label');
    const r = document.createElement('input');
    r.type = 'radio';
    r.name = 'v-cash';
    r.value = o.value;
    r.checked = o.value === value;
    if (o.disabled) r.disabled = true;
    const sp = document.createElement('span');
    sp.textContent = o.text;
    l.append(r, sp);
    radios.appendChild(l);
  });
  wrap.append(label, radios);
  return {
    wrap,
    value: () => {
      const r = radios.querySelector('input:checked');
      return r ? r.value : '';
    },
  };
}

async function voucherDialog(vkind, existing, preset) {
  const [opts, def] = await Promise.all([invoke('voucher_options'), invoke('tx_defaults')]);
  const receipt = vkind === 1;
  const kindWord = receipt ? 'قبض' : 'صرف';
  const { box, err, actions } = dialogShell(
    existing ? 'تعديل سند ' + kindWord : 'سند ' + kindWord
  );

  // رقم السند (تلقائي، وثابت عند التعديل)
  const noLine = document.createElement('div');
  noLine.className = 'dialog-note';
  noLine.textContent = 'رقم السند: ' + (existing ? existing.vno_text : String(receipt ? opts.next_receipt : opts.next_payment));

  const accOptions = (opts.accounts || []).map((a) => ({
    key: a.key,
    text: a.text + ' — ' + (VOUCHER_ROLE[a.role] || 'حساب'),
  }));
  // سند قديم على حساب رئيسي بقى له فروع: بنخلي الحساب ظاهر في القايمة عشان ما يتغيّرش
  // من غير ما المستخدم يشوفه، والحفظ هيطلب منه يختار فرع.
  if (existing && existing.account_key && !accOptions.some((o) => o.key === existing.account_key)) {
    accOptions.unshift({ key: existing.account_key, text: existing.account_text || existing.account_key });
  }
  // الحساب المطلوب (من التعديل أو من زرار السداد/التحصيل) لو مش في القايمة — زي رئيسي
  // له فروع — بنختار أول حساب صالح بدل ما الكومبو يفضل فاضي والحفظ يفشل بـ«اختر الحساب»
  const wantKey = (existing && existing.account_key) || (preset && preset.accountKey) || '';
  const pickKey = accOptions.some((o) => o.key === wantKey) ? wantKey : (accOptions[0] && accOptions[0].key);
  const acc = txFieldSelect('الحساب', accOptions, pickKey);
  const date = dateField('التاريخ', existing ? existing.date : def.date);
  const amount = field('المبلغ', existing ? existing.amount_text : '');
  const notes = field('البيان', existing ? existing.notes : '');
  const useBank = !!existing && !!opts.bank_key && existing.treasury_key === opts.bank_key;
  const cash = voucherRadio(
    'الدفع',
    [
      { value: 'cash', text: 'نقدي', disabled: !opts.cash_key },
      { value: 'bank', text: 'بنك', disabled: !opts.bank_key },
    ],
    useBank ? 'bank' : 'cash'
  );
  // ---------- التخصيص على فواتير مفتوحة (اختياري) ----------
  // السند بيفضل على الحساب زي ما هو، والقسم ده بيوزّع المبلغ على فواتير،
  // والباقي بيبقى دفعة مقدمة (رصيد دائن). لو اتساب فاضي، مفيش أي تخصيص.
  const allocWrap = document.createElement('div');
  allocWrap.className = 'voucher-alloc';
  const allocHead = document.createElement('div');
  allocHead.className = 'alloc-head';
  const allocTitle = document.createElement('span');
  allocTitle.className = 'alloc-t';
  allocTitle.textContent = 'تخصيص على فواتير (اختياري)';
  allocHead.append(allocTitle);
  const allocTable = document.createElement('table');
  allocTable.className = 'alloc-table';
  allocTable.innerHTML =
    '<thead><tr><th>الفاتورة</th><th class="num">الإجمالي</th><th class="num">المتبقي</th><th class="num">المخصص</th></tr></thead>';
  const allocBody = document.createElement('tbody');
  allocTable.appendChild(allocBody);
  const allocSum = document.createElement('div');
  allocSum.className = 'alloc-sum';
  const allocEmpty = document.createElement('div');
  allocEmpty.className = 'dialog-note';
  allocEmpty.textContent = 'مفيش فواتير مفتوحة على الحساب ده.';
  const allocBox = document.createElement('div');
  allocBox.className = 'alloc-box';
  allocBox.append(allocTable, allocSum, allocEmpty);
  allocWrap.append(allocHead, allocBox);
  box.classList.add('voucher');

  let openList = [];
  const allocInputs = new Map(); // رقم الفاتورة → input

  function allocTotal() {
    let t = 0;
    allocInputs.forEach((inp) => {
      t += voucherNum(inp.value) || 0;
    });
    return t;
  }

  function updateAllocSum() {
    const parsed = voucherNum(amount.input.value);
    const amt = parsed === null ? 0 : parsed;
    const used = allocTotal();
    const rest = amt - used;
    allocSum.textContent = '';
    const sp = (txt, cls) => {
      const s = document.createElement('span');
      if (cls) s.className = cls;
      s.textContent = txt;
      return s;
    };
    allocSum.append(
      sp(parsed === null ? 'المبلغ غير صحيح' : 'المبلغ: ' + mNum(amt), parsed === null ? 'over' : ''),
      sp('المخصص: ' + mNum(used)),
      sp(rest >= 0 ? 'الباقي ' + mNum(rest) : 'المخصص أكبر من مبلغ السند', rest >= 0 ? 'rest' : 'over')
    );
  }

  function renderAlloc() {
    allocBody.textContent = '';
    allocInputs.clear();
    const known = new Map();
    if (existing && Array.isArray(existing.allocs)) {
      existing.allocs.forEach((a) => known.set(a.no, a.amount_text || ''));
    }
    openList.forEach((inv) => {
      const tr = document.createElement('tr');
      const tdName = document.createElement('td');
      tdName.textContent = 'فاتورة رقم ' + inv.no + ' — ' + inv.date;
      const tdTotal = document.createElement('td');
      tdTotal.className = 'num';
      tdTotal.textContent = inv.total_text;
      const tdRem = document.createElement('td');
      tdRem.className = 'num';
      tdRem.textContent = inv.remaining_text;
      const tdAlloc = document.createElement('td');
      tdAlloc.className = 'num';
      const inp = document.createElement('input');
      inp.type = 'text';
      inp.inputMode = 'decimal';
      inp.value = known.get(inv.no) || '';
      inp.addEventListener('input', () => {
        inp.classList.toggle('on', !!inp.value.trim());
        updateAllocSum();
      });
      inp.addEventListener('blur', () => {
        const raw = inp.value.trim();
        const v = raw ? voucherNum(raw) : null;
        // بنعيد تنسيق المبلغ بس لو مفهوم. النص الغلط بيفضل زي ما هو عشان
        // الحفظ يوقّف ويقول عليه، بدل ما يتحول لرقم تاني في الخفا.
        inp.value = v === null ? raw : mNum(v);
        inp.classList.toggle('on', !!inp.value);
        updateAllocSum();
      });
      inp.classList.toggle('on', !!inp.value);
      allocInputs.set(inv.no, inp);
      tdAlloc.appendChild(inp);
      tr.append(tdName, tdTotal, tdRem, tdAlloc);
      allocBody.appendChild(tr);
    });
    allocEmpty.hidden = openList.length > 0;
    allocTable.hidden = openList.length === 0;
    updateAllocSum();
  }

  async function loadOpenInvoices() {
    const key = acc.input.value;
    if (!key) {
      openList = [];
      renderAlloc();
      return;
    }
    try {
      openList = await invoke('voucher_open_invoices', { account: key, vkind: vkind, cur: existing ? existing.no : null });
    } catch (e) {
      openList = [];
    }
    renderAlloc();
  }

  acc.input.addEventListener('change', loadOpenInvoices);
  amount.input.addEventListener('input', updateAllocSum);

  const frag = document.createDocumentFragment();
  frag.append(noLine, date.wrap, acc.wrap, amount.wrap, notes.wrap, cash.wrap, allocWrap);
  // دفتر لسه مفيش فيه حسابات خالص: نوضّح بدل ما الكومبو يطلع فاضي والحفظ يفشل
  if (!accOptions.length) {
    const noAcc = document.createElement('div');
    noAcc.className = 'dialog-note';
    noAcc.textContent = 'مفيش حسابات — أضف حسابًا من تبويب الأصناف والحسابات والخزائن الأول.';
    frag.insertBefore(noAcc, date.wrap);
  }
  box.insertBefore(frag, err.nextSibling);
  loadOpenInvoices();

  const treasuryKey = () => (cash.value() === 'bank' ? opts.bank_key : opts.cash_key);

  if (existing) {
    actions.append(
      button('حذف السند', 'danger', async () => {
        const ok = await confirmDialog('حذف سند ' + kindWord, 'سيُحذف السند وأثره على الخزينة ورصيد الحساب. هل أنت متأكد؟', 'حذف');
        if (!ok) return;
        try {
          await invoke('tx_delete', { no: existing.no });
          closeDialog();
          await loadStatement();
          setStatus('تم حذف سند ' + kindWord);
        } catch (e) {
          err.textContent = typeof e === 'string' ? e : e.message;
        }
      })
    );
  }
  actions.append(
    button('إلغاء', '', closeDialog),
    button('حفظ', 'primary', async () => {
      try {
        if (voucherNum(amount.input.value) === null) {
          err.textContent = 'المبلغ غير صحيح. الفاصلة فاصل آلاف بس (مثال: 1,000).';
          return;
        }
        // التخصيصات اللي فيها مبلغ بس هي اللي بتتبعت، وأي مبلغ مش مفهوم بيوقف الحفظ
        const allocs = [];
        let bad = '';
        allocInputs.forEach((inp, no) => {
          const raw = inp.value.trim();
          if (!raw) return;
          const v = voucherNum(raw);
          if (v === null) {
            bad = raw;
            return;
          }
          if (v > 0) allocs.push({ no: no, amount: raw });
        });
        if (bad) {
          err.textContent = 'مبلغ التخصيص غير صحيح: ' + bad + '. الفاصلة فاصل آلاف بس (مثال: 1,000).';
          return;
        }
        const msg = await invoke('voucher_save', {
          cur: existing ? existing.no : null,
          vkind: vkind,
          date: isoOf(date.input),
          account: acc.input.value,
          treasury: treasuryKey(),
          amount: amount.input.value,
          notes: notes.input.value,
          allocs: allocs,
        });
        closeDialog();
        await loadStatement();
        if (preset && typeof preset.after === 'function') await preset.after();
        setStatus(msg);
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    })
  );
  amount.input.focus();
}

el('v-receipt').addEventListener('click', () => voucherDialog(1, null).catch(showError));
el('v-payment').addEventListener('click', () => voucherDialog(2, null).catch(showError));

// عرض حركات صنف واحد جوه تبويب الخزينة (النقطة ١٢)
function showItemMoves(dto) {
  document.querySelectorAll('.tab').forEach((b) => {
    if (b.dataset.tab !== undefined) b.classList.toggle('active', b.dataset.tab === '2');
  });
  el('columns').hidden = true;
  el('view-invoice').hidden = true;
  el('view-treasury').hidden = false;
  el('view-stock').hidden = true;
  el('view-recon').hidden = true;
  el('view-accounts').hidden = true;
  el('st-treasury').value = String(dto.tid);
  renderStatement(dto);
  setStatus('');
}
